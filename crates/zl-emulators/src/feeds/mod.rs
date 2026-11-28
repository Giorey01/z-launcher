//! Asking one release source: the request, the conditional `ETag` handshake and the mapping of
//! what can go wrong to a [`Problem`]. A source kind is one module: [`forge`] for the releases of
//! GitHub and of Forgejo and Gitea forges, [`index`] for a page that lists versions.

mod forge;
mod index;

use zl_config::emulators::USER_AGENT;
use zl_net::{HttpClient, HttpError, HttpResponse};
use zl_platforms::{ReleaseSource, SourceKind};

use crate::model::{LatestRelease, Problem};

/// What a source answered.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fetched {
    /// A release, with the `ETag` to send next time.
    Fresh {
        /// The latest release.
        latest: Box<LatestRelease>,
        /// The `ETag` of the answer.
        etag: Option<String>,
    },
    /// The source said nothing changed since the `ETag` that was sent.
    NotModified,
}

/// The address that is asked for `source`; also the key of its saved answer.
pub(crate) fn request_url(source: &ReleaseSource) -> String {
    match &source.kind {
        SourceKind::Github {
            repo, prereleases, ..
        } => forge::releases_url(
            &format!("https://api.github.com/repos/{repo}"),
            *prereleases,
        ),
        SourceKind::Forgejo {
            host,
            repo,
            prereleases,
            ..
        } => forge::releases_url(&format!("https://{host}/api/v1/repos/{repo}"), *prereleases),
        SourceKind::Index { index_url, .. } => index_url.clone(),
    }
}

/// Asks `source` for its latest release. `etag` is the one saved from the last answer: when the
/// source still has that version the answer is [`Fetched::NotModified`] and costs it nothing (a
/// conditional request does not count against GitHub's limit).
pub(crate) fn fetch(
    client: &dyn HttpClient,
    source: &ReleaseSource,
    etag: Option<&str>,
) -> Result<Fetched, Problem> {
    let url = request_url(source);
    let Some(response) = get_conditional(client, &url, accept_of(source), etag)? else {
        return Ok(Fetched::NotModified);
    };
    let latest = match &source.kind {
        SourceKind::Index {
            list_pattern,
            download_url,
            ..
        } => index::latest(&response.body, list_pattern, download_url)?,
        SourceKind::Github {
            asset, prereleases, ..
        }
        | SourceKind::Forgejo {
            asset, prereleases, ..
        } => forge::latest(
            &response.body,
            asset,
            *prereleases,
            source.version_pattern(),
        )?,
    };
    Ok(Fetched::Fresh {
        latest: Box::new(latest),
        etag: response.header("etag").map(str::to_string),
    })
}

/// The `Accept` header a kind of source wants.
fn accept_of(source: &ReleaseSource) -> &'static str {
    match source.kind {
        SourceKind::Github { .. } => "application/vnd.github+json",
        SourceKind::Forgejo { .. } => "application/json",
        SourceKind::Index { .. } => "text/html",
    }
}

/// A GET with the app's `User-Agent`, and `If-None-Match` when there is an `ETag`; `None` when
/// the source answered "not modified".
fn get_conditional(
    client: &dyn HttpClient,
    url: &str,
    accept: &str,
    etag: Option<&str>,
) -> Result<Option<HttpResponse>, Problem> {
    let mut headers = vec![("User-Agent", USER_AGENT), ("Accept", accept)];
    if let Some(tag) = etag {
        headers.push(("If-None-Match", tag));
    }
    match client.get(url, &headers) {
        Ok(response) => classify(response),
        Err(HttpError::Status(404)) => Err(Problem::NotFound),
        Err(HttpError::Status(_)) => Err(Problem::BadResponse),
        Err(_) => Err(Problem::Network),
    }
}

/// Turns a response into the body to read, "not modified" or a problem.
fn classify(response: HttpResponse) -> Result<Option<HttpResponse>, Problem> {
    match response.status {
        304 => Ok(None),
        200..=299 => Ok(Some(response)),
        404 => Err(Problem::NotFound),
        429 => Err(Problem::RateLimited),
        403 if is_out_of_requests(&response) => Err(Problem::RateLimited),
        _ => Err(Problem::BadResponse),
    }
}

/// Whether a `403` is the forge saying the anonymous allowance is spent.
fn is_out_of_requests(response: &HttpResponse) -> bool {
    response.header("x-ratelimit-remaining") == Some("0")
        || response.header("retry-after").is_some()
}

#[cfg(test)]
mod tests;
