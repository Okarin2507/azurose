//! Consolidated engine query integration test suite sharing `query_fixture::APP_DIR_LOCK`.

#[path = "../support/mock.rs"]
mod mock;
#[path = "../support/query_fixture.rs"]
mod fixture;

mod lookups;
mod queries;
