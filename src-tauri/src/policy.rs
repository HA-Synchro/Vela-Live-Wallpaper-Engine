//! Pause policy. Pure function, covered by the policy matrix tests.
//!
//! Rules (page 8 of the build plan):
//!   Fullscreen app on the same display  -> pause that display (default)
//!   On battery (unplugged)              -> pause all
//!   Session locked or display off       -> pause all
//!   Remote desktop session              -> pause all
//!   User pause from tray or UI          -> pause all
//! Every rule is a toggle in Settings.

use crate::settings::Settings;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Environment {
    /// A foreground window covers the whole monitor and is not shell or Vela.
    pub fullscreen: bool,
    /// PC is on battery power.
    pub on_battery: bool,
    /// Session is locked or the display is off.
    pub locked: bool,
    /// Remote desktop session.
    pub remote: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseScope {
    All,
    Display(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseReason {
    User,
    Fullscreen,
    Battery,
    Lock,
    Remote,
}

impl PauseReason {
    pub fn as_str(self) -> &'static str {
        match self {
            PauseReason::User => "user",
            PauseReason::Fullscreen => "fullscreen",
            PauseReason::Battery => "battery",
            PauseReason::Lock => "lock",
            PauseReason::Remote => "remote",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseDecision {
    Running,
    Paused {
        scope: PauseScope,
        reason: PauseReason,
    },
}

/// Evaluate the rules for one display.
pub fn evaluate(
    env: Environment,
    settings: &Settings,
    user_paused: bool,
    display_key: &str,
) -> PauseDecision {
    if user_paused {
        return PauseDecision::Paused {
            scope: PauseScope::All,
            reason: PauseReason::User,
        };
    }
    if env.locked && settings.pause_locked {
        return PauseDecision::Paused {
            scope: PauseScope::All,
            reason: PauseReason::Lock,
        };
    }
    if env.remote && settings.pause_remote {
        return PauseDecision::Paused {
            scope: PauseScope::All,
            reason: PauseReason::Remote,
        };
    }
    if env.on_battery && settings.pause_on_battery {
        return PauseDecision::Paused {
            scope: PauseScope::All,
            reason: PauseReason::Battery,
        };
    }
    if env.fullscreen && settings.pause_fullscreen {
        return PauseDecision::Paused {
            scope: PauseScope::Display(display_key.to_string()),
            reason: PauseReason::Fullscreen,
        };
    }
    PauseDecision::Running
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: &str = "display-1";

    fn env() -> Environment {
        Environment::default()
    }

    #[test]
    fn quiet_desktop_runs() {
        assert_eq!(
            evaluate(env(), &Settings::default(), false, DISPLAY),
            PauseDecision::Running
        );
    }

    #[test]
    fn user_pause_pauses_everything() {
        let decision = evaluate(env(), &Settings::default(), true, DISPLAY);
        assert_eq!(
            decision,
            PauseDecision::Paused {
                scope: PauseScope::All,
                reason: PauseReason::User
            }
        );
    }

    #[test]
    fn fullscreen_pauses_only_that_display() {
        let input = Environment {
            fullscreen: true,
            ..env()
        };
        let decision = evaluate(input, &Settings::default(), false, DISPLAY);
        assert_eq!(
            decision,
            PauseDecision::Paused {
                scope: PauseScope::Display(DISPLAY.to_string()),
                reason: PauseReason::Fullscreen
            }
        );
    }

    #[test]
    fn fullscreen_rule_can_be_turned_off() {
        let settings = Settings {
            pause_fullscreen: false,
            ..Settings::default()
        };
        let input = Environment {
            fullscreen: true,
            ..env()
        };
        assert_eq!(
            evaluate(input, &settings, false, DISPLAY),
            PauseDecision::Running
        );
    }

    #[test]
    fn battery_pauses_all() {
        let input = Environment {
            on_battery: true,
            ..env()
        };
        assert_eq!(
            evaluate(input, &Settings::default(), false, DISPLAY),
            PauseDecision::Paused {
                scope: PauseScope::All,
                reason: PauseReason::Battery
            }
        );
    }

    #[test]
    fn lock_pauses_all() {
        let input = Environment {
            locked: true,
            ..env()
        };
        assert_eq!(
            evaluate(input, &Settings::default(), false, DISPLAY),
            PauseDecision::Paused {
                scope: PauseScope::All,
                reason: PauseReason::Lock
            }
        );
    }

    #[test]
    fn remote_pauses_all() {
        let input = Environment {
            remote: true,
            ..env()
        };
        assert_eq!(
            evaluate(input, &Settings::default(), false, DISPLAY),
            PauseDecision::Paused {
                scope: PauseScope::All,
                reason: PauseReason::Remote
            }
        );
    }

    #[test]
    fn every_rule_is_a_toggle() {
        let settings = Settings {
            pause_fullscreen: false,
            pause_on_battery: false,
            pause_locked: false,
            pause_remote: false,
            ..Settings::default()
        };
        let input = Environment {
            fullscreen: true,
            on_battery: true,
            locked: true,
            remote: true,
        };
        assert_eq!(
            evaluate(input, &settings, false, DISPLAY),
            PauseDecision::Running
        );
        // Master pause still works.
        assert!(matches!(
            evaluate(input, &settings, true, DISPLAY),
            PauseDecision::Paused {
                reason: PauseReason::User,
                ..
            }
        ));
    }

    #[test]
    fn user_pause_beats_every_automatic_rule() {
        let input = Environment {
            fullscreen: true,
            on_battery: true,
            locked: true,
            remote: true,
        };
        let decision = evaluate(input, &Settings::default(), true, DISPLAY);
        assert!(matches!(
            decision,
            PauseDecision::Paused {
                scope: PauseScope::All,
                reason: PauseReason::User
            }
        ));
    }

    #[test]
    fn lock_beats_battery_and_battery_beats_fullscreen() {
        let locked = Environment {
            fullscreen: true,
            on_battery: true,
            locked: true,
            remote: false,
        };
        assert!(matches!(
            evaluate(locked, &Settings::default(), false, DISPLAY),
            PauseDecision::Paused {
                reason: PauseReason::Lock,
                ..
            }
        ));
        let battery = Environment {
            fullscreen: true,
            on_battery: true,
            locked: false,
            remote: false,
        };
        assert!(matches!(
            evaluate(battery, &Settings::default(), false, DISPLAY),
            PauseDecision::Paused {
                reason: PauseReason::Battery,
                ..
            }
        ));
    }

    #[test]
    fn display_scope_is_per_display() {
        let input = Environment {
            fullscreen: true,
            ..env()
        };
        let first = evaluate(input, &Settings::default(), false, "display-1");
        let second = evaluate(input, &Settings::default(), false, "display-2");
        match (first, second) {
            (
                PauseDecision::Paused {
                    scope: PauseScope::Display(a),
                    ..
                },
                PauseDecision::Paused {
                    scope: PauseScope::Display(b),
                    ..
                },
            ) => {
                assert_eq!(a, "display-1");
                assert_eq!(b, "display-2");
            }
            other => panic!("expected display scopes, got {other:?}"),
        }
    }
}
