pub(super) const VARY: &str = "Vary: Accept-Encoding\r\n";
pub(super) const GZIP: &str = "Vary: Accept-Encoding\r\nContent-Encoding: gzip\r\n";

#[derive(Default)]
pub(super) struct Encoding {
    gzip: Option<f32>,
    identity: Option<f32>,
    wildcard: Option<f32>,
}

impl Encoding {
    pub(super) fn accept(&mut self, value: &str) {
        for part in value.split(',') {
            let (name, q) = match part.split_once(';') {
                None => (part, 1.),
                Some((name, weight)) => {
                    let quality = weight
                        .split_once('=')
                        .filter(|(key, _)| key.trim().eq_ignore_ascii_case("q"))
                        .and_then(|(_, q)| q.trim().parse::<f32>().ok())
                        .filter(|q| (0.0..=1.0).contains(q));
                    (name, quality.unwrap_or(0.))
                }
            };
            match name.trim().to_ascii_lowercase().as_str() {
                "gzip" | "x-gzip" => self.gzip = Some(q),
                "identity" => self.identity = Some(q),
                "*" => self.wildcard = Some(q),
                _ => {}
            }
        }
    }

    pub(super) fn gzip(&self) -> bool {
        let q = self.gzip.or(self.wildcard).unwrap_or(0.);
        q > 0. && q >= self.identity.unwrap_or(0.)
    }

    pub(super) fn identity(&self) -> bool {
        self.identity.or(self.wildcard) != Some(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_codings_override_the_wildcard_across_header_lines() {
        let mut encoding = Encoding::default();
        assert!(!encoding.gzip() && encoding.identity());
        encoding.accept("br, *;q=0");
        assert!(!encoding.gzip() && !encoding.identity());
        encoding.accept("GZip; Q=0.8, identity;q=0.2");
        assert!(encoding.gzip() && encoding.identity());
        let mut disabled = Encoding::default();
        disabled.accept("gzip;q=0, *");
        assert!(!disabled.gzip() && disabled.identity());
        let mut preferred = Encoding::default();
        preferred.accept("gzip;q=0.5, identity");
        assert!(!preferred.gzip() && preferred.identity());
    }
}
