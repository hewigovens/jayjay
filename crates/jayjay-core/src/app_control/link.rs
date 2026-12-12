use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};

/// A `jayjay://open?path=…` link: a repository, and optionally the revset, change and file to show in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryLink {
    pub path: String,
    pub revset: Option<String>,
    pub change: Option<String>,
    pub file: Option<String>,
}

impl RepositoryLink {
    /// None unless the text is a `jayjay://open` link that names a path; an empty value counts as absent.
    pub fn parse(link: &str) -> Option<Self> {
        let rest = link.strip_prefix("jayjay://open")?;
        let query = rest.strip_prefix('/').unwrap_or(rest).strip_prefix('?')?;
        let query = query.split('#').next()?;
        let value = |name: &str| {
            let (_, value) = query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(key, _)| *key == name)?;
            let value = percent_decode_str(value).decode_utf8().ok()?;
            (!value.is_empty()).then(|| value.into_owned())
        };
        Some(Self {
            path: value("path")?,
            revset: value("revset"),
            change: value("change"),
            file: value("file"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_links_decode_their_parts_and_need_a_path() {
        let link = RepositoryLink::parse(
            "jayjay://open?path=%2Fhome%2Fme%2Fmy%20repo&revset=%3A%3A%40&change=&file=src%2Fa+b.rs",
        );

        assert_eq!(
            link,
            Some(RepositoryLink {
                path: "/home/me/my repo".to_owned(),
                revset: Some("::@".to_owned()),
                change: None,
                file: Some("src/a+b.rs".to_owned()),
            })
        );
        for other in [
            "jayjay://open?revset=@",
            "jayjay://open?path=",
            "jayjay://close?path=/repo",
            "/home/me/jayjay://open?path=/repo",
        ] {
            assert_eq!(RepositoryLink::parse(other), None, "{other}");
        }
    }
}
