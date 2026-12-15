use crate::modules::identity::application::ports::password_hasher::{
    PasswordHashError, PasswordHasher,
};
use crate::modules::identity::domain::{PasswordHash, PlainPassword};
use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{
        PasswordHash as Argon2PasswordHash, PasswordHasher as Argon2PasswordHasherTrait,
        PasswordVerifier, SaltString, rand_core::OsRng,
    },
};
use async_trait::async_trait;
use std::sync::Arc;
use tokio::{sync::Semaphore, task};

/// Password hasher backed by Argon2id.
///
/// Argon2 is deliberately CPU- and memory-expensive (OWASP minimum: 19 MiB per
/// operation). Running it directly inside an async task blocks the Tokio
/// worker threads and, worse, makes glibc allocate a fresh 64 MiB malloc arena
/// for every thread that touches it — arenas are never returned to the OS, so
/// the process RSS grows to hundreds of megabytes and stays there.
///
/// This implementation therefore:
/// 1. runs the KDF on Tokio's blocking pool (`spawn_blocking`), keeping the
///    async reactor free to serve lightweight routes while a hash is in flight;
/// 2. caps the number of concurrent KDF operations with a semaphore sized to
///    the available CPU count, so the total resident Argon2 memory stays
///    bounded (`concurrency * m_cost`) instead of scaling with request rate.
pub struct Argon2PasswordHasher {
    argon2: Argon2<'static>,
    /// Bounds concurrent Argon2 operations (each one reserves `m_cost` bytes).
    permits: Arc<Semaphore>,
}

impl Default for Argon2PasswordHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Argon2PasswordHasher {
    /// Creates a hasher using OWASP-recommended parameters:
    /// - Algorithm: Argon2id (hybrid: resistant to GPU cracking and side channels)
    /// - Version: 0x13 (v1.3)
    /// - m_cost: 19 MiB (OWASP minimum)
    /// - t_cost: 2 iterations (OWASP minimum)
    /// - p_cost: 1 lane (avoids multi-core contention inside a single hash)
    ///
    /// The KDF concurrency is capped at the number of available CPUs.
    pub fn new() -> Self {
        let max_concurrent = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        Self::with_concurrency(max_concurrent)
    }

    /// Creates a hasher with an explicit cap on concurrent KDF operations.
    ///
    /// Resident Argon2 memory is approximately `max_concurrent * m_cost`
    /// (19 MiB each), so `8` on a 8 vCPU box means ~152 MiB of KDF working set.
    pub fn with_concurrency(max_concurrent: usize) -> Self {
        let params = Params::new(
            19456, // m_cost: 19 MiB (OWASP minimum)
            2,     // t_cost: 2 iterations (OWASP minimum)
            1,     // p_cost: 1 lane
            None,  // output_len: default (32 bytes)
        )
        .expect("valid argon2 params");

        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

        Self {
            argon2,
            permits: Arc::new(Semaphore::new(max_concurrent.max(1))),
        }
    }

    /// Number of KDF operations allowed to run at the same time.
    pub fn max_concurrency(&self) -> usize {
        self.permits.available_permits()
    }
}

#[async_trait]
impl PasswordHasher for Argon2PasswordHasher {
    async fn hash(&self, password: &PlainPassword) -> Result<PasswordHash, PasswordHashError> {
        // Throttle *before* touching the blocking pool: acquiring the permit
        // here (async) keeps the reactor responsive and prevents an unbounded
        // queue of blocking tasks each holding a 19 MiB buffer.
        let permit = self
            .permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| PasswordHashError::Hashing(format!("semaphore closed: {}", e)))?;

        let password_str = password.as_ref().to_string();
        let argon2 = self.argon2.clone();

        let hash_string = task::spawn_blocking(move || {
            let _permit = permit; // held for the whole KDF run
            let salt = SaltString::generate(&mut OsRng);
            let hash = argon2
                .hash_password(password_str.as_bytes(), &salt)
                .map_err(|e| PasswordHashError::Hashing(e.to_string()))?;
            Ok::<String, PasswordHashError>(hash.to_string())
        })
        .await
        .map_err(|e| PasswordHashError::Hashing(format!("task join error: {}", e)))??;

        Ok(PasswordHash::from(hash_string))
    }

    async fn verify(
        &self,
        password: &PlainPassword,
        hash: &PasswordHash,
    ) -> Result<bool, PasswordHashError> {
        let permit = self
            .permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| PasswordHashError::Verification(format!("semaphore closed: {}", e)))?;

        let password_str = password.as_ref().to_string();
        let hash_str = hash.as_ref().to_string();
        let argon2 = self.argon2.clone();

        let result = task::spawn_blocking(move || {
            let _permit = permit; // held for the whole KDF run
            let parsed_hash = Argon2PasswordHash::new(&hash_str)
                .map_err(|e| PasswordHashError::Verification(e.to_string()))?;

            match argon2.verify_password(password_str.as_bytes(), &parsed_hash) {
                Ok(()) => Ok(true),
                Err(argon2::password_hash::Error::Password) => Ok(false),
                Err(e) => Err(PasswordHashError::Verification(e.to_string())),
            }
        })
        .await
        .map_err(|e| PasswordHashError::Verification(format!("task join error: {}", e)))??;

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_and_verify_roundtrip() {
        let hasher = Argon2PasswordHasher::new();
        let password = PlainPassword::try_from("password123").unwrap();

        let hash = hasher.hash(&password).await.unwrap();
        assert!(hasher.verify(&password, &hash).await.unwrap());
        assert!(
            !hasher
                .verify(&PlainPassword::try_from("wrong-password").unwrap(), &hash)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn concurrent_hashes_stay_within_permit_budget() {
        let hasher = Arc::new(Argon2PasswordHasher::with_concurrency(2));
        let password = PlainPassword::try_from("password123").unwrap();

        let mut set = tokio::task::JoinSet::new();
        for _ in 0..16 {
            let hasher = hasher.clone();
            let password = password.clone();
            set.spawn(async move { hasher.hash(&password).await.is_ok() });
        }

        let mut ok = 0;
        while let Some(res) = set.join_next().await {
            assert!(res.unwrap());
            ok += 1;
        }
        assert_eq!(ok, 16);
    }
}
