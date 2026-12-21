use std::fmt;

const ACCOUNT_SCOPE_VERSION: &str = "v1";
const MAX_COMPONENT_BYTES: usize = 160;

/// A bounded, length-prefixed account identity created at the account boundary.
///
/// The encoded value is stable and collision-safe for a `(provider, subject)`
/// pair, but it is not a secret. Callers must not log it or use it as a display
/// name. The raw provider and subject are not retained separately.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct AccountScope(String);

impl AccountScope {
    pub fn from_provider_subject(
        provider: &str,
        subject: &str,
    ) -> Result<Self, AccountScopeError> {
        validate_component(AccountScopeComponent::Provider, provider)?;
        validate_component(AccountScopeComponent::Subject, subject)?;

        Ok(Self(format!(
            "{ACCOUNT_SCOPE_VERSION}:{}:{provider}{}:{subject}",
            provider.len(),
            subject.len(),
        )))
    }

    /// Returns the stable key form for a downstream identity boundary.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccountScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AccountScope(..)")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountScopeComponent {
    Provider,
    Subject,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountScopeError {
    Empty(AccountScopeComponent),
    Unnormalized(AccountScopeComponent),
    ControlCharacter(AccountScopeComponent),
    TooLong {
        component: AccountScopeComponent,
        bytes: usize,
    },
}

impl fmt::Display for AccountScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty(component) => write!(formatter, "empty {component:?} component"),
            Self::Unnormalized(component) => {
                write!(formatter, "unnormalized {component:?} component")
            }
            Self::ControlCharacter(component) => {
                write!(formatter, "control character in {component:?} component")
            }
            Self::TooLong { component, bytes } => {
                write!(formatter, "{component:?} component is {bytes} bytes")
            }
        }
    }
}

fn validate_component(
    component: AccountScopeComponent,
    value: &str,
) -> Result<(), AccountScopeError> {
    if value.is_empty() {
        return Err(AccountScopeError::Empty(component));
    }
    if value.chars().any(char::is_control) {
        return Err(AccountScopeError::ControlCharacter(component));
    }
    if value.trim() != value {
        return Err(AccountScopeError::Unnormalized(component));
    }
    if value.len() > MAX_COMPONENT_BYTES {
        return Err(AccountScopeError::TooLong {
            component,
            bytes: value.len(),
        });
    }
    Ok(())
}

/// The in-memory login session boundary.
///
/// A session contains only the opaque account scope and a monotonic generation.
/// Authentication credentials and account display data are intentionally kept
/// outside this type.
#[derive(Clone, Eq, PartialEq)]
pub struct LoginSession {
    account_scope: AccountScope,
    generation: u64,
}

impl LoginSession {
    pub fn account_scope(&self) -> &AccountScope {
        &self.account_scope
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

impl fmt::Debug for LoginSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoginSession")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionError {
    AlreadyActive,
    GenerationExhausted,
}

impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyActive => formatter.write_str("a login session is already active"),
            Self::GenerationExhausted => formatter.write_str("login session generation exhausted"),
        }
    }
}

#[derive(Default)]
pub struct LoginSessionManager {
    current: Option<LoginSession>,
    generation: u64,
}

impl LoginSessionManager {
    pub fn current(&self) -> Option<&LoginSession> {
        self.current.as_ref()
    }

    /// Returns the latest fencing generation, including after logout/expiry.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn login(
        &mut self,
        account_scope: AccountScope,
    ) -> Result<&LoginSession, SessionError> {
        if self.current.is_some() {
            return Err(SessionError::AlreadyActive);
        }
        self.start(account_scope)?;
        Ok(self.current.as_ref().expect("session installed by start"))
    }

    pub fn switch_account(
        &mut self,
        account_scope: AccountScope,
    ) -> Result<&LoginSession, SessionError> {
        self.start(account_scope)?;
        Ok(self.current.as_ref().expect("session installed by start"))
    }

    pub fn logout(&mut self) -> Result<Option<LoginSession>, SessionError> {
        self.end_session()
    }

    pub fn expire(&mut self) -> Result<Option<LoginSession>, SessionError> {
        self.end_session()
    }

    fn start(&mut self, account_scope: AccountScope) -> Result<(), SessionError> {
        let generation = self.next_generation()?;
        self.current = Some(LoginSession {
            account_scope,
            generation,
        });
        Ok(())
    }

    fn end_session(&mut self) -> Result<Option<LoginSession>, SessionError> {
        if self.current.is_none() {
            return Ok(None);
        }
        self.next_generation()?;
        Ok(self.current.take())
    }

    fn next_generation(&mut self) -> Result<u64, SessionError> {
        let next = self
            .generation
            .checked_add(1)
            .ok_or(SessionError::GenerationExhausted)?;
        self.generation = next;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(provider: &str, subject: &str) -> AccountScope {
        AccountScope::from_provider_subject(provider, subject).expect("valid account scope")
    }

    #[test]
    fn account_scope_is_stable_and_length_prefixed() {
        let first = scope("latestnews", "subject-123");
        let second = scope("latestnews", "subject-123");

        assert_eq!(first, second);
        assert_eq!(first.as_str(), "v1:10:latestnews11:subject-123");
    }

    #[test]
    fn account_scope_does_not_merge_component_boundaries() {
        let first = scope("a:b", "c");
        let second = scope("a", "b:c");

        assert_ne!(first, second);
        assert_ne!(first.as_str(), second.as_str());
    }

    #[test]
    fn account_scope_rejects_empty_whitespace_control_and_oversized_components() {
        assert_eq!(
            AccountScope::from_provider_subject("", "subject"),
            Err(AccountScopeError::Empty(AccountScopeComponent::Provider))
        );
        assert_eq!(
            AccountScope::from_provider_subject("provider", " subject"),
            Err(AccountScopeError::Unnormalized(AccountScopeComponent::Subject))
        );
        assert_eq!(
            AccountScope::from_provider_subject("provider\n", "subject"),
            Err(AccountScopeError::ControlCharacter(AccountScopeComponent::Provider))
        );
        assert_eq!(
            AccountScope::from_provider_subject(&"p".repeat(MAX_COMPONENT_BYTES + 1), "subject"),
            Err(AccountScopeError::TooLong {
                component: AccountScopeComponent::Provider,
                bytes: MAX_COMPONENT_BYTES + 1,
            })
        );
    }

    #[test]
    fn session_manager_starts_and_rejects_implicit_second_login() {
        let mut manager = LoginSessionManager::default();
        let first_scope = scope("provider", "first");
        let first = manager.login(first_scope.clone()).expect("first login");

        assert_eq!(first.account_scope(), &first_scope);
        assert_eq!(first.generation(), 1);
        assert_eq!(manager.generation(), 1);
        assert_eq!(
            manager.login(scope("provider", "second")),
            Err(SessionError::AlreadyActive)
        );
        assert_eq!(manager.current().map(LoginSession::generation), Some(1));
    }

    #[test]
    fn switching_account_fences_old_generation_and_changes_scope() {
        let mut manager = LoginSessionManager::default();
        manager
            .login(scope("provider", "first"))
            .expect("first login");
        let switched_scope = scope("provider", "second");
        let switched = manager
            .switch_account(switched_scope.clone())
            .expect("account switch");

        assert_eq!(switched.account_scope(), &switched_scope);
        assert_eq!(switched.generation(), 2);
        assert_eq!(manager.generation(), 2);
    }

    #[test]
    fn logout_and_expiry_clear_session_and_advance_fencing_generation() {
        let mut manager = LoginSessionManager::default();
        manager
            .login(scope("provider", "first"))
            .expect("first login");
        let logged_out = manager.logout().expect("logout").expect("active session");

        assert_eq!(logged_out.generation(), 1);
        assert!(manager.current().is_none());
        assert_eq!(manager.generation(), 2);
        assert_eq!(manager.logout().expect("empty logout"), None);
        assert_eq!(manager.generation(), 2);

        manager
            .login(scope("provider", "second"))
            .expect("second login");
        let expired = manager.expire().expect("expiry").expect("active session");
        assert_eq!(expired.generation(), 3);
        assert!(manager.current().is_none());
        assert_eq!(manager.generation(), 4);
    }

    #[test]
    fn generation_overflow_keeps_the_active_session_unchanged() {
        let mut manager = LoginSessionManager::default();
        manager
            .login(scope("provider", "first"))
            .expect("first login");
        manager.generation = u64::MAX;
        let current = manager.current().cloned().expect("active session");

        assert_eq!(
            manager.switch_account(scope("provider", "second")),
            Err(SessionError::GenerationExhausted)
        );
        assert_eq!(manager.current(), Some(&current));
        assert_eq!(manager.generation(), u64::MAX);
    }
}
