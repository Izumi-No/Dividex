//! Process-level tuning for the Tokio runtime and the system allocator.
//!
//! # Why this exists
//!
//! Argon2 password hashing reserves 19 MiB per operation (OWASP minimum
//! `m_cost`). On glibc, every thread that performs a large allocation gets
//! its own 64 MiB malloc *arena*, and arenas are never returned to the
//! operating system. With Transparent Huge Pages enabled (`always`), the
//! resident pages become 2 MiB huge pages, which cannot be partially
//! released either.
//!
//! The observable symptom was a backend process holding ~740 MB RSS after a
//! short load test, with the footprint never shrinking again.
//!
//! Three mitigations are applied here:
//!
//! 1. `mallopt(M_ARENA_MAX, ...)` caps the number of malloc arenas, so the
//!    Argon2 working set is consolidated instead of being duplicated per
//!    thread. This must run before worker threads are spawned.
//! 2. `mallopt(M_MMAP_THRESHOLD, 19 MiB)` pins the mmap threshold at the
//!    Argon2 working-set size. Without this, glibc dynamically raises the
//!    threshold after seeing large frees, causing subsequent Argon2 buffers
//!    to come from the heap (fragmenting arenas) instead of being mmap'd and
//!    returned via `munmap`.
//! 3. The Tokio blocking pool is capped (`max_blocking_threads`). Tokio's
//!    default of 512 is far more than this service needs and is what allows
//!    an unbounded number of concurrent Argon2 buffers to exist at once.

/// Argon2 `m_cost` in bytes (19 MiB). Used to pin the mmap threshold.
pub const ARGON2_M_COST_BYTES: i32 = 19 * 1024 * 1024;

/// Environment variable to override the allocator arena cap.
pub const MALLOC_ARENA_MAX_ENV: &str = "DIVIDEX_MALLOC_ARENA_MAX";

/// Default number of glibc malloc arenas to keep.
///
/// Two is a good compromise: one is enough to avoid arena-lock contention on
/// the hot path, two keeps a spare arena for a thread that is momentarily
/// allocating while another thread holds the first one.
pub const DEFAULT_ARENA_MAX: i32 = 2;

/// Environment variable to override the blocking-thread cap.
pub const MAX_BLOCKING_THREADS_ENV: &str = "DIVIDEX_MAX_BLOCKING_THREADS";

/// Default cap for Tokio's blocking pool.
///
/// Sized to the CPU count because the only meaningful blocking work in this
/// service is Argon2 hashing, which is CPU-bound.
pub const DEFAULT_MAX_BLOCKING_THREADS: usize = 32;

/// Applies allocator tuning. Must be called before any worker thread starts.
pub fn tune_allocator() {
    #[cfg(all(target_env = "gnu", target_pointer_width = "64"))]
    {
        // Import libc only on glibc 64-bit targets
        #[allow(unused_imports)]
        use libc::{M_ARENA_MAX, M_MMAP_THRESHOLD, M_TRIM_THRESHOLD, mallopt};

        let arena_max = std::env::var(MALLOC_ARENA_MAX_ENV)
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_ARENA_MAX);

        // SAFETY: `mallopt` is safe to call at any point during the lifetime of
        // the process; glibc documents these as settable at runtime and
        // they only affect allocations created afterwards.
        unsafe {
            // Cap the number of malloc arenas. Arenas are never returned to the OS;
            // each thread that does a large allocation gets its own 64 MiB arena.
            mallopt(M_ARENA_MAX, arena_max);

            // Pin the mmap threshold at the Argon2 working-set size (19 MiB).
            // Without this, glibc dynamically raises the threshold after seeing
            // large frees, causing subsequent Argon2 buffers to come from the heap
            // (fragmenting arenas) instead of being mmap'd and returned via munmap.
            mallopt(M_MMAP_THRESHOLD, ARGON2_M_COST_BYTES);

            // Trim threshold: release free memory at the top of the heap back to the
            // OS when it exceeds 128 KiB. The default (128 KiB) is fine, but we set
            // it explicitly to document the intent and guard against distro patches.
            mallopt(M_TRIM_THRESHOLD, 128 * 1024);
        }

        tracing::info!(
            arena_max,
            mmap_threshold_mib = ARGON2_M_COST_BYTES / (1024 * 1024),
            trim_threshold_kib = 128,
            "glibc malloc tuning applied (arena cap + pinned mmap threshold + trim)"
        );
    }

    #[cfg(not(all(target_env = "gnu", target_pointer_width = "64")))]
    {
        tracing::info!("allocator arena tuning not applicable on this platform");
    }
}

/// Resolves the blocking-thread cap from the environment, falling back to the
/// CPU count (bounded by [`DEFAULT_MAX_BLOCKING_THREADS`]).
pub fn max_blocking_threads() -> usize {
    std::env::var(MAX_BLOCKING_THREADS_ENV)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(DEFAULT_MAX_BLOCKING_THREADS)
        })
}

/// Resolves the number of Tokio worker threads from the environment.
pub fn worker_threads() -> usize {
    std::env::var("DIVIDEX_WORKER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
        })
}
