use std::{
    collections::HashSet,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use rand::RngExt;

/// Names a tunnel in its public URL, such as `k3x9q2mfa81zt0bw`.
///
/// Until there are tokens, knowing the id is all it takes to use a tunnel,
/// so it must be impossible to guess.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TunnelId(String);

impl TunnelId {
    const LENGTH: usize = 16;
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

    fn random() -> Self {
        // This generator is safe for secrets; not every one in `rand` is.
        let mut rng = rand::rng();
        let id = (0..Self::LENGTH)
            .map(|_| char::from(Self::ALPHABET[rng.random_range(0..Self::ALPHABET.len())]))
            .collect();
        Self(id)
    }
}

impl fmt::Display for TunnelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The tunnels that are open right now. Clones share the same list.
#[derive(Debug, Clone, Default)]
pub struct Tunnels(Arc<Mutex<HashSet<TunnelId>>>);

impl Tunnels {
    /// Opens a tunnel, which stays open until the returned value is dropped.
    #[must_use = "the tunnel closes as soon as this is dropped"]
    pub fn open(&self) -> Tunnel {
        let mut ids = self.lock();
        loop {
            let id = TunnelId::random();
            // `insert` says no if the id is taken. That will practically never happen.
            if ids.insert(id.clone()) {
                return Tunnel {
                    id,
                    tunnels: self.clone(),
                };
            }
        }
    }

    #[must_use]
    pub fn contains(&self, id: &TunnelId) -> bool {
        self.lock().contains(id)
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<TunnelId>> {
        // An error means another task panicked while holding the lock. Each change to the
        // list is a single step, so it can't be half done, and the list is still right.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An open tunnel. Dropping it takes it off the list, however the connection ended.
#[derive(Debug)]
pub struct Tunnel {
    id: TunnelId,
    tunnels: Tunnels,
}

impl Tunnel {
    #[must_use]
    pub fn id(&self) -> &TunnelId {
        &self.id
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.tunnels.lock().remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_16_lowercase_letters_or_digits() {
        // Many ids, because one could look right by luck.
        for _ in 0..1000 {
            let id = TunnelId::random().to_string();
            assert_eq!(id.len(), 16, "{id}");
            assert!(
                id.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                "{id}"
            );
        }
    }

    #[test]
    fn ids_differ() {
        let ids: HashSet<_> = (0..1000).map(|_| TunnelId::random()).collect();
        assert_eq!(ids.len(), 1000);
    }

    #[test]
    fn a_tunnel_is_listed_only_while_it_exists() {
        let tunnels = Tunnels::default();

        let tunnel = tunnels.open();
        assert!(tunnels.contains(tunnel.id()));

        let id = tunnel.id().clone();
        drop(tunnel);
        assert!(!tunnels.contains(&id));
    }
}
