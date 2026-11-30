//! Plan entitlements for the hosted product.
//!
//! The pilot has no payment gateway: paid plans are activated manually by the
//! operator, while `free` is the self-serve default. This module is the single
//! source of truth for what each plan allows. The deployment-wide account and
//! workspace caps stay in force as hard ceilings on top of these values.

/// Feature and capacity limits for one plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanLimits {
    /// Maximum workspaces an account may see and own.
    pub max_workspaces: usize,
    /// Added workspace members (the owner does not count toward this limit).
    pub max_members: usize,
    /// Guest review links / the review hub.
    pub review_hub: bool,
    /// Publishing directly to connected social platforms.
    pub social_publish: bool,
    /// Analytics dashboards beyond the basic planner.
    pub analytics: bool,
}

impl PlanLimits {
    /// Workspace cap with the deployment-wide ceiling applied.
    pub fn workspace_cap(self) -> usize {
        self.max_workspaces.min(crate::workspaces::MAX_WORKSPACES)
    }

    /// Member cap with the deployment-wide account ceiling applied.
    pub fn member_cap(self) -> usize {
        self.max_members.min(crate::store::MAX_ACCOUNTS)
    }
}

/// Free: one personal workspace, no added members, no premium features.
pub const FREE: PlanLimits = PlanLimits {
    max_workspaces: 1,
    max_members: 0,
    review_hub: false,
    social_publish: false,
    analytics: false,
};

/// Starter: the solo-creator paid tier, still one workspace and one user.
pub const STARTER: PlanLimits = PlanLimits {
    max_workspaces: 1,
    max_members: 0,
    review_hub: false,
    social_publish: false,
    analytics: false,
};

/// Growth: small teams — up to five workspaces and five members, plus analytics.
pub const GROWTH: PlanLimits = PlanLimits {
    max_workspaces: 5,
    max_members: 5,
    review_hub: false,
    social_publish: false,
    analytics: true,
};

/// Agency: client workspaces, review hub, and social publishing.
pub const AGENCY: PlanLimits = PlanLimits {
    max_workspaces: 20,
    max_members: 20,
    review_hub: true,
    social_publish: true,
    analytics: true,
};

/// Enterprise: the largest tier, still bounded by the deployment hard caps.
pub const ENTERPRISE: PlanLimits = PlanLimits {
    max_workspaces: 50,
    max_members: 50,
    review_hub: true,
    social_publish: true,
    analytics: true,
};

/// Canonical plan names, cheapest first.
pub const PLAN_NAMES: [&str; 5] = ["free", "starter", "growth", "agency", "enterprise"];

/// Maps legacy plan names and casing onto the canonical plan id.
/// Unknown values fall back to `free` so an unset/old snapshots stay usable.
pub fn normalize(plan: &str) -> &'static str {
    match plan.trim().to_ascii_lowercase().as_str() {
        "starter" => "starter",
        "growth" | "pro" => "growth",
        "agency" | "business" => "agency",
        "enterprise" => "enterprise",
        _ => "free",
    }
}

/// Limits for a plan (aliases and legacy names are normalized first).
pub fn limits(plan: &str) -> PlanLimits {
    match normalize(plan) {
        "starter" => STARTER,
        "growth" => GROWTH,
        "agency" => AGENCY,
        "enterprise" => ENTERPRISE,
        _ => FREE,
    }
}

/// Whether the plan includes the guest review hub.
pub fn allows_review_hub(plan: &str) -> bool {
    limits(plan).review_hub
}

/// Whether the plan includes direct social publishing.
pub fn allows_social_publish(plan: &str) -> bool {
    limits(plan).social_publish
}

/// Whether the plan includes analytics dashboards.
pub fn allows_analytics(plan: &str) -> bool {
    limits(plan).analytics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::MAX_ACCOUNTS;
    use crate::workspaces::MAX_WORKSPACES;

    #[test]
    fn plan_matrix_matches_the_offer() {
        assert_eq!(
            limits("free"),
            PlanLimits {
                max_workspaces: 1,
                max_members: 0,
                review_hub: false,
                social_publish: false,
                analytics: false,
            }
        );
        assert_eq!(limits("starter").max_workspaces, 1);
        assert_eq!(limits("starter").max_members, 0);
        assert_eq!(limits("growth").max_workspaces, 5);
        assert_eq!(limits("growth").max_members, 5);
        assert_eq!(limits("agency").max_workspaces, 20);
        assert_eq!(limits("agency").max_members, 20);
        assert_eq!(limits("enterprise").max_workspaces, 50);
        assert_eq!(limits("enterprise").max_members, 50);
    }

    #[test]
    fn legacy_names_and_casing_are_normalized() {
        assert_eq!(normalize("pro"), "growth");
        assert_eq!(normalize("business"), "agency");
        assert_eq!(normalize(" BUSINESS "), "agency");
        assert_eq!(normalize("Enterprise"), "enterprise");
        assert_eq!(normalize("platinum"), "free");
        assert_eq!(limits("pro"), limits("growth"));
        assert_eq!(limits("business"), limits("agency"));
        assert_eq!(limits("platinum"), limits("free"));
    }

    #[test]
    fn feature_gates_are_tiered() {
        for plan in ["free", "starter", "growth"] {
            assert!(!allows_review_hub(plan), "{plan}");
            assert!(!allows_social_publish(plan), "{plan}");
        }
        for plan in ["agency", "business", "enterprise"] {
            assert!(allows_review_hub(plan), "{plan}");
            assert!(allows_social_publish(plan), "{plan}");
            assert!(allows_analytics(plan), "{plan}");
        }
        for plan in ["free", "starter"] {
            assert!(!allows_analytics(plan), "{plan}");
        }
        assert!(allows_analytics("growth"));
        assert!(allows_analytics("pro"));
    }

    #[test]
    fn deployment_caps_are_hard_ceilings() {
        for plan in PLAN_NAMES {
            let limits = limits(plan);
            assert!(
                limits.workspace_cap() <= MAX_WORKSPACES,
                "{plan} exceeds the workspace ceiling"
            );
            assert!(
                limits.member_cap() <= MAX_ACCOUNTS,
                "{plan} exceeds the account ceiling"
            );
        }
        assert_eq!(limits("enterprise").workspace_cap(), MAX_WORKSPACES);
        assert_eq!(limits("enterprise").member_cap(), MAX_ACCOUNTS);
    }
}
