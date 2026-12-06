pub mod cql;
pub mod flare;

use crate::client::cql::CqlClient;
use crate::client::flare::FlareClient;
use crate::config::Auth;
use crate::model::FeasibilityRequest;
use futures_util::FutureExt;
use std::time::Instant;

#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub(crate) enum TargetClient {
    Cql(CqlClient),
    Flare(FlareClient),
}

impl TargetClient {
    pub(crate) async fn execute<'a>(
        &self,
        request: &'a mut FeasibilityRequest,
    ) -> anyhow::Result<&'a mut FeasibilityRequest> {
        let now = Instant::now();
        let r = match self {
            TargetClient::Cql(cql) => cql.execute(request).boxed().await,
            TargetClient::Flare(flare) => flare.execute(request).boxed().await,
        }?;
        // will be capped at ~292 billion years
        r.result_duration = Some(i64::try_from(now.elapsed().as_secs()).unwrap_or(i64::MAX));
        Ok(r)
    }
}

#[derive(Clone)]
struct HttpEndpoint {
    base_url: String,
    auth: Option<Auth>,
}
