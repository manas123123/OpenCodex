//! Pure state machine and transition logic for the Authentication & Onboarding gate.

use crate::codex::{AccountStatus, LoginStartInfo};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AuthMethod {
    ChatGpt,
    DeviceCode,
    ApiKey,
}

impl AuthMethod {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT browser sign-in",
            Self::DeviceCode => "Device code sign-in",
            Self::ApiKey => "API key",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum OnboardingStep {
    Checking,
    CliUnavailable {
        message: String,
    },
    AuthRequired,
    AuthInProgress {
        method: AuthMethod,
        login_id: Option<String>,
        auth_url: Option<String>,
        verification_url: Option<String>,
        user_code: Option<String>,
    },
    AuthError {
        message: String,
    },
    Setup {
        account_label: String,
        plan_label: Option<String>,
        email: Option<String>,
    },
    Ready,
}

impl OnboardingStep {
    /// Zero-based stage index for the 3-node step progress indicator (`Connect`, `Account`, `Workspace`).
    pub(crate) const fn stage_index(&self) -> usize {
        match self {
            Self::Checking | Self::CliUnavailable { .. } => 0,
            Self::AuthRequired | Self::AuthInProgress { .. } | Self::AuthError { .. } => 1,
            Self::Setup { .. } | Self::Ready => 2,
        }
    }

    pub(crate) const fn is_waiting(&self) -> bool {
        matches!(self, Self::Checking | Self::AuthInProgress { .. })
    }

    pub(crate) const fn is_error(&self) -> bool {
        matches!(self, Self::CliUnavailable { .. } | Self::AuthError { .. })
    }

    pub(crate) const fn is_setup(&self) -> bool {
        matches!(self, Self::Setup { .. })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct OnboardingState {
    pub step: OnboardingStep,
    pub cli_connected: bool,
    pub account_checked: bool,
    pub api_key_open: bool,
    pub pending_method: Option<AuthMethod>,
    pub preview_only: bool,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self::new_live()
    }
}

impl OnboardingState {
    pub(crate) fn new_live() -> Self {
        Self {
            step: OnboardingStep::Checking,
            cli_connected: false,
            account_checked: false,
            api_key_open: false,
            pending_method: None,
            preview_only: false,
        }
    }

    pub(crate) fn new_ready_preview() -> Self {
        Self {
            step: OnboardingStep::Ready,
            cli_connected: true,
            account_checked: true,
            api_key_open: false,
            pending_method: None,
            preview_only: true,
        }
    }

    pub(crate) fn new_onboarding_preview(step: OnboardingStep) -> Self {
        Self {
            cli_connected: !matches!(step, OnboardingStep::CliUnavailable { .. }),
            account_checked: matches!(step, OnboardingStep::Setup { .. } | OnboardingStep::Ready),
            api_key_open: false,
            pending_method: None,
            preview_only: true,
            step,
        }
    }

    pub(crate) fn is_blocking(&self) -> bool {
        self.step != OnboardingStep::Ready
    }

    pub(crate) fn on_connected(&mut self) {
        self.cli_connected = true;
        if matches!(self.step, OnboardingStep::CliUnavailable { .. }) {
            self.step = OnboardingStep::Checking;
        }
    }

    pub(crate) fn on_disconnected(&mut self, message: String) {
        self.cli_connected = false;
        self.account_checked = false;
        self.pending_method = None;
        if self.is_blocking() {
            self.step = OnboardingStep::CliUnavailable { message };
        }
    }

    pub(crate) fn on_retry_check(&mut self) {
        self.cli_connected = false;
        self.account_checked = false;
        self.pending_method = None;
        self.step = OnboardingStep::Checking;
    }

    pub(crate) fn on_account_status(&mut self, status: &AccountStatus, onboarding_completed: bool) {
        self.cli_connected = true;
        self.account_checked = true;
        self.pending_method = None;

        if let Some(account) = &status.account {
            if onboarding_completed {
                self.step = OnboardingStep::Ready;
            } else {
                self.step = OnboardingStep::Setup {
                    account_label: account.display_label().to_owned(),
                    plan_label: account.plan_type.clone(),
                    email: account.email.clone(),
                };
            }
        } else if !status.requires_openai_auth {
            if onboarding_completed {
                self.step = OnboardingStep::Ready;
            } else {
                self.step = OnboardingStep::Setup {
                    account_label: "Local Codex session".to_owned(),
                    plan_label: None,
                    email: None,
                };
            }
        } else {
            self.step = OnboardingStep::AuthRequired;
        }
    }

    pub(crate) fn on_account_read_failed(&mut self, message: String) {
        self.account_checked = false;
        self.pending_method = None;
        if self.is_blocking() {
            self.step = OnboardingStep::AuthError { message };
        }
    }

    pub(crate) fn begin_login(&mut self, method: AuthMethod) {
        self.pending_method = Some(method);
        self.step = OnboardingStep::AuthInProgress {
            method,
            login_id: None,
            auth_url: None,
            verification_url: None,
            user_code: None,
        };
    }

    pub(crate) fn on_login_started(&mut self, info: LoginStartInfo, onboarding_completed: bool) {
        let method = self.pending_method.unwrap_or(AuthMethod::ChatGpt);
        if info.immediate {
            self.pending_method = None;
            if onboarding_completed {
                self.step = OnboardingStep::Ready;
            } else {
                self.step = OnboardingStep::Setup {
                    account_label: "API key".to_owned(),
                    plan_label: None,
                    email: None,
                };
            }
            return;
        }
        self.step = OnboardingStep::AuthInProgress {
            method,
            login_id: info.login_id,
            auth_url: info.auth_url,
            verification_url: info.verification_url,
            user_code: info.user_code,
        };
    }

    pub(crate) fn on_login_start_failed(&mut self, message: String) {
        self.pending_method = None;
        self.step = OnboardingStep::AuthError { message };
    }

    pub(crate) fn on_login_completed(&mut self, success: bool, error: Option<String>) {
        if !success {
            self.pending_method = None;
            self.step = OnboardingStep::AuthError {
                message: error.unwrap_or_else(|| "Sign-in was canceled or failed.".into()),
            };
        }
        // On success, backend calls `read_account()` to populate full account info
        // and advance cleanly to `Setup` or `Ready`.
    }

    pub(crate) fn on_login_canceled(&mut self) {
        self.pending_method = None;
        self.step = OnboardingStep::AuthRequired;
    }

    pub(crate) fn on_logged_out(&mut self) {
        self.account_checked = false;
        self.pending_method = None;
        self.api_key_open = false;
        self.step = OnboardingStep::AuthRequired;
    }

    pub(crate) fn complete_setup(&mut self) {
        self.step = OnboardingStep::Ready;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex::AccountInfo;

    fn chatgpt_account() -> AccountInfo {
        AccountInfo {
            kind: "chatgpt".into(),
            email: Some("dev@example.com".into()),
            plan_type: Some("pro".into()),
            workspace_name: None,
        }
    }

    #[test]
    fn fresh_unauthenticated_user_completes_full_flow() {
        let mut s = OnboardingState::new_live();
        assert!(s.is_blocking());
        assert_eq!(s.step, OnboardingStep::Checking);

        s.on_connected();
        assert!(s.cli_connected);

        s.on_account_status(
            &AccountStatus {
                account: None,
                requires_openai_auth: true,
            },
            false,
        );
        assert_eq!(s.step, OnboardingStep::AuthRequired);

        s.begin_login(AuthMethod::ChatGpt);
        s.on_login_started(
            LoginStartInfo {
                login_id: Some("login-1".into()),
                auth_url: Some("https://example.com/auth".into()),
                verification_url: None,
                user_code: None,
                immediate: false,
            },
            false,
        );
        assert!(matches!(
            &s.step,
            OnboardingStep::AuthInProgress {
                login_id: Some(id),
                auth_url: Some(_),
                ..
            } if id == "login-1"
        ));

        s.on_login_completed(true, None);
        s.on_account_status(
            &AccountStatus {
                account: Some(chatgpt_account()),
                requires_openai_auth: true,
            },
            false,
        );
        assert!(matches!(
            &s.step,
            OnboardingStep::Setup {
                account_label,
                plan_label: Some(plan),
                email: Some(email),
            } if account_label == "ChatGPT" && plan == "pro" && email == "dev@example.com"
        ));

        s.complete_setup();
        assert!(!s.is_blocking());
        assert_eq!(s.step, OnboardingStep::Ready);
    }

    #[test]
    fn already_authenticated_first_run_skips_login_to_setup() {
        let mut s = OnboardingState::new_live();
        s.on_account_status(
            &AccountStatus {
                account: Some(chatgpt_account()),
                requires_openai_auth: true,
            },
            false,
        );
        assert!(matches!(s.step, OnboardingStep::Setup { .. }));
    }

    #[test]
    fn returning_onboarded_authenticated_user_goes_straight_to_ready() {
        let mut s = OnboardingState::new_live();
        s.on_account_status(
            &AccountStatus {
                account: Some(chatgpt_account()),
                requires_openai_auth: true,
            },
            true,
        );
        assert_eq!(s.step, OnboardingStep::Ready);
        assert!(!s.is_blocking());
    }

    #[test]
    fn missing_cli_lands_on_unavailable_and_retry_returns_to_checking() {
        let mut s = OnboardingState::new_live();
        s.on_disconnected("codex binary not found".into());
        assert!(matches!(
            &s.step,
            OnboardingStep::CliUnavailable { message } if message.contains("not found")
        ));
        s.on_retry_check();
        assert_eq!(s.step, OnboardingStep::Checking);
    }

    #[test]
    fn login_failure_and_mid_use_sign_out_gate_cleanly() {
        let mut s = OnboardingState::new_live();
        s.begin_login(AuthMethod::DeviceCode);
        s.on_login_completed(false, Some("Expired code".into()));
        assert!(matches!(
            &s.step,
            OnboardingStep::AuthError { message } if message == "Expired code"
        ));
        s.on_login_canceled();
        assert_eq!(s.step, OnboardingStep::AuthRequired);

        s.complete_setup();
        assert!(!s.is_blocking());
        s.on_logged_out();
        assert!(s.is_blocking());
        assert_eq!(s.step, OnboardingStep::AuthRequired);
    }
}
