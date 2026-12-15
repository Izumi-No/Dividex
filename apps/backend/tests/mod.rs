//! Test modules for the identity service

#[cfg(test)]
mod integration {
    pub mod containers;
    pub mod identity_flow_test;
}

#[cfg(test)]
mod contract {
    pub mod openapi_test;
}

#[cfg(test)]
mod unit {
    pub mod infrastructure {
        pub mod password_hasher_test;
        pub mod valkey_publisher_test;
    }
    pub mod application {
        pub mod billing_handler_test;
        pub mod handlers_test;
        pub mod household_handler_test;
    }
    pub mod domain {
        pub mod value_objects_test;
    }
}
