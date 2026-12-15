#[cfg(test)]
mod vault_integration_tests {
    use crate::modules::identity::application::ports::vault::VaultClient;
    use crate::modules::identity::infrastructure::vault::OpenBaoClient;

    #[tokio::test]
    #[ignore = "requires running OpenBao instance"]
    async fn test_get_paseto_keys_from_openbao() {
        let client = OpenBaoClient::from_env()
            .await
            .expect("Failed to create OpenBao client");
        let keys = client
            .get_paseto_keys()
            .await
            .expect("Failed to get PASETO keys");

        assert!(!keys.symmetric_key.as_ref().is_empty());
    }

    #[tokio::test]
    #[ignore = "requires running OpenBao instance"]
    async fn test_rotate_paseto_keys() {
        let client = OpenBaoClient::from_env()
            .await
            .expect("Failed to create OpenBao client");
        let keys = client
            .rotate_paseto_keys()
            .await
            .expect("Failed to rotate PASETO keys");

        assert!(!keys.symmetric_key.as_ref().is_empty());

        // Verify we can read the new keys back
        let keys2 = client
            .get_paseto_keys()
            .await
            .expect("Failed to get PASETO keys after rotation");
        assert_eq!(keys.symmetric_key.as_ref(), keys2.symmetric_key.as_ref());
    }
}
