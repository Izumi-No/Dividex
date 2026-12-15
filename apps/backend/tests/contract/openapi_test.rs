//! Contract tests for OpenAPI specification
//!
//! Validates that the generated OpenAPI spec is valid and matches expectations.

#[cfg(feature = "api-docs")]
mod contract_tests {
    use utoipa::Modify;
    use utoipa::OpenApi;
    use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};

    #[derive(OpenApi)]
    #[openapi(
        paths(
            backend::modules::identity::infrastructure::api::routes::register,
            backend::modules::identity::infrastructure::api::routes::login,
            backend::modules::identity::infrastructure::api::routes::refresh,
            backend::modules::identity::infrastructure::api::routes::logout,
            backend::modules::identity::infrastructure::api::routes::get_current_user,
            backend::modules::identity::infrastructure::api::routes::change_password,
            backend::modules::identity::infrastructure::api::routes::demote_user,
            backend::modules::identity::infrastructure::api::routes::remove_user,
        ),
        components(schemas(
            backend::modules::identity::application::dtos::input::RegisterInput,
            backend::modules::identity::application::dtos::input::LoginInput,
            backend::modules::identity::application::dtos::input::RefreshInput,
            backend::modules::identity::application::dtos::input::RevokeInput,
            backend::modules::identity::application::dtos::input::ChangePasswordInput,
            backend::modules::identity::application::dtos::input::DemoteInput,
            backend::modules::identity::application::dtos::input::RemoveInput,
            backend::modules::identity::application::dtos::output::AuthTokens,
            backend::modules::identity::application::dtos::output::UserView,
        )),
        security(
            ("bearer_auth" = [])
        ),
        tags(
            (name = "auth", description = "Authentication endpoints"),
            (name = "users", description = "User management endpoints"),
        ),
        modifiers(&SecurityAddon)
    )]
    struct ApiDoc;

    struct SecurityAddon;

    impl Modify for SecurityAddon {
        fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
            if let Some(components) = openapi.components.as_mut() {
                components.add_security_scheme(
                    "bearer_auth",
                    SecurityScheme::Http(
                        HttpBuilder::new()
                            .scheme(HttpAuthScheme::Bearer)
                            .bearer_format("JWT")
                            .build(),
                    ),
                );
            }
        }
    }

    #[test]
    fn openapi_spec_is_valid() {
        let spec = ApiDoc::openapi();
        let json = serde_json::to_value(&spec).unwrap();

        // Basic structure validation
        assert!(json.get("openapi").is_some());
        assert!(json.get("info").is_some());
        assert!(json.get("paths").is_some());
        assert!(json.get("components").is_some());

        // Check paths exist
        let paths = json.get("paths").unwrap().as_object().unwrap();
        assert!(paths.contains_key("/auth/register"));
        assert!(paths.contains_key("/auth/login"));
        assert!(paths.contains_key("/auth/refresh"));
        assert!(paths.contains_key("/auth/logout"));
        assert!(paths.contains_key("/users/me"));
        assert!(paths.contains_key("/users/password"));
        assert!(paths.contains_key("/users/{user_id}/demote"));
        assert!(paths.contains_key("/users/{user_id}"));
    }

    #[test]
    fn openapi_spec_has_security_scheme() {
        let spec = ApiDoc::openapi();
        let json = serde_json::to_value(&spec).unwrap();

        let components = json.get("components").unwrap().as_object().unwrap();
        assert!(components.contains_key("securitySchemes"));

        let security_schemes = components
            .get("securitySchemes")
            .unwrap()
            .as_object()
            .unwrap();
        assert!(security_schemes.contains_key("bearer_auth"));
    }

    #[test]
    fn openapi_spec_has_required_schemas() {
        let spec = ApiDoc::openapi();
        let json = serde_json::to_value(&spec).unwrap();

        let schemas = json
            .get("components")
            .and_then(|c| c.get("schemas"))
            .and_then(|s| s.as_object())
            .unwrap();

        assert!(schemas.contains_key("RegisterInput"));
        assert!(schemas.contains_key("LoginInput"));
        assert!(schemas.contains_key("RefreshInput"));
        assert!(schemas.contains_key("RevokeInput"));
        assert!(schemas.contains_key("ChangePasswordInput"));
        assert!(schemas.contains_key("DemoteInput"));
        assert!(schemas.contains_key("RemoveInput"));
        assert!(schemas.contains_key("AuthTokens"));
        assert!(schemas.contains_key("UserView"));
    }
}

#[cfg(not(feature = "api-docs"))]
mod contract_tests {
    #[test]
    fn api_docs_feature_not_enabled() {
        // This test passes when api-docs feature is not enabled
    }
}
