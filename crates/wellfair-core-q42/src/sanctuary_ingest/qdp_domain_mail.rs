//! Domain-Based QDP Communications & Rule-Bearing Mail System (`draft-webcivics-QDP`).
//!
//! Context-domains (`alexmercer.me`, `sanctuary.alexmercer.me`, `project-aether.coop`) act as QDP agents
//! with `_qdp.<domain>` DNS TXT anchors and `/.well-known/QDP` RDF profiles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use serde::{Deserialize, Serialize};

/// 48-byte hardware-aligned QualiaDB Super-Quin (`#[repr(C)]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(C)]
pub struct NQuin48 {
    pub subject: u64,
    pub predicate: u64,
    pub object: u64,
    pub context: u64,
    pub metadata: u64,
    pub parity: u64,
}

impl NQuin48 {
    #[inline]
    pub const fn new(
        subject: u64,
        predicate: u64,
        object: u64,
        context: u64,
        metadata: u64,
    ) -> Self {
        Self {
            subject,
            predicate,
            object,
            context,
            metadata,
            parity: subject ^ predicate ^ object ^ context,
        }
    }

    #[inline]
    pub const fn verify_parity(&self) -> bool {
        (self.subject ^ self.predicate ^ self.object ^ self.context) == self.parity
    }
}

/// Canonical 64-bit FNV-1a hash matching `qualia-core-db::q_hash`.
pub const fn q_hash_u64(s: &str) -> u64 {
    let bytes = s.as_bytes();
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x100000001b3);
        i += 1;
    }
    hash
}

/// QDP Agent Type (`draft-webcivics-QDP` §1 & `qualia-client-core::domains::AgentType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QdpAgentType {
    NaturalPerson,
    Organization,
    AiAgent,
    HumanitarianService,
    ContentProvider,
    Group,
}

impl QdpAgentType {
    pub const fn qdp_token(self) -> &'static str {
        match self {
            Self::NaturalPerson => "person",
            Self::Organization => "org",
            Self::AiAgent => "ai",
            Self::HumanitarianService => "service",
            Self::ContentProvider => "content",
            Self::Group => "group",
        }
    }

    pub const fn rdf_class(self) -> &'static str {
        match self {
            Self::NaturalPerson => "foaf:Person",
            Self::Organization | Self::Group => "schema:Organization",
            Self::AiAgent => "QDP:AIAgent",
            Self::HumanitarianService => "QDP:EssentialService",
            Self::ContentProvider => "QDP:ContentProvider",
        }
    }
}

/// Domain ownership model: single natural person or M:N agreement-governed group/cooperative.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainOwner {
    Personal { natural_person_did: String },
    Group { governing_agreement_id: String },
}

/// A Context-Domain (or subdomain) acting as a QDP Agent (`draft-webcivics-QDP`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QdpContextDomain {
    /// Dotted domain name (e.g. `alexmercer.me`, `sanctuary.alexmercer.me`, `aether-commons.coop`).
    pub domain_name: String,
    pub agent_type: QdpAgentType,
    pub owner: DomainOwner,
    /// Contextually-isolated Front-Door DID published at `_qdp.<domain>` (`qdp:signer`).
    pub front_door_did: String,
    /// Optional parent domain for family/child or project subdomains.
    pub parent_domain: Option<String>,
    /// Context label (`"Personal Sanctuary"`, `"Work"`, `"Cooperative Project"`).
    pub context_label: String,
    pub nym_mixnet_address: Option<String>,
    pub ecash_address: Option<String>,
    pub profile_url: Option<String>,
}

impl QdpContextDomain {
    /// DNS record name where the QDP front-door TXT anchor lives (`_qdp.<domain>`).
    pub fn qdp_dns_record_name(&self) -> String {
        format!("_qdp.{}", self.domain_name)
    }

    /// Generates the compact `_qdp.<domain>` DNS TXT record value (`draft-webcivics-QDP` §3.6).
    pub fn to_qdp_dns_txt(&self) -> String {
        let mut parts = vec![
            format!("qdp:signer <{}>", self.front_door_did),
            format!("qdp:agentType \"{}\"", self.agent_type.qdp_token()),
        ];
        if let Some(ref nym) = self.nym_mixnet_address {
            parts.push(format!("qdp:nym \"{nym}\""));
        }
        if let Some(ref ecash) = self.ecash_address {
            parts.push(format!("qdp:ecash \"{ecash}\""));
        }
        if let Some(ref url) = self.profile_url {
            parts.push(format!("qdp:profile <{url}>"));
        }
        parts.join(" ; ")
    }

    /// Generates the rich `/.well-known/QDP` RDF Turtle profile (`draft-webcivics-QDP` §3.1).
    pub fn to_well_known_qdp_turtle(&self) -> String {
        let mut ttl = String::new();
        ttl.push_str("@prefix qdp: <https://webcivics.github.io/QDP/ontdev/QDP#> .\n");
        ttl.push_str("@prefix foaf: <http://xmlns.com/foaf/0.1/> .\n");
        ttl.push_str("@prefix schema: <https://schema.org/> .\n\n");
        ttl.push_str(&format!(
            "<https://{}/.well-known/QDP#agent>\n  a {} ;\n  qdp:domain \"{}\" ;\n  qdp:signer <{}> ;\n  qdp:contextLabel \"{}\"",
            self.domain_name,
            self.agent_type.rdf_class(),
            self.domain_name,
            self.front_door_did,
            self.context_label
        ));
        if let Some(ref nym) = self.nym_mixnet_address {
            ttl.push_str(&format!(" ;\n  qdp:nymAddress \"{nym}\""));
        }
        if let Some(ref ecash) = self.ecash_address {
            ttl.push_str(&format!(" ;\n  qdp:ecashAddress \"{ecash}\""));
        }
        ttl.push_str(" .\n");
        ttl
    }
}

/// Kind of rule-bearing mailbox on a QDP Context-Domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MailboxAddressKind {
    /// Purpose inbox (`frontdoor@`, `junkmail@`, `mygov@`, `newsletters@`, `clinical@`, `legal@`).
    PurposeInbox,
    /// Per-relationship pairwise address (`dr-rostova@alexmercer.me`) bound to one relationship DID.
    RelationshipPairwise,
    /// Deliberate domain catch-all (`catchall@domain`) routed straight to quarantine.
    DeliberateCatchallQuarantine,
}

/// Procedural and semantic rules governing a `DomainMailboxAddress` (`qualia-client-core::domains::MailRules`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxRules {
    pub quarantine_by_default: bool,
    pub require_verified_sender_did: bool,
    pub priority: i8,
    pub retention_days: u32,
    pub notify_on_receipt: bool,
    pub semantic_route_agreement_id: Option<String>,
}

/// A rule-bearing mailbox address (`local@domain`) on a `QdpContextDomain`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainMailboxAddress {
    pub full_address: String,
    pub local_part: String,
    pub domain_name: String,
    pub kind: MailboxAddressKind,
    pub relationship_did: Option<String>,
    pub governing_agreement_id: Option<String>,
    pub rules: MailboxRules,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainMailDeliveryOutcome {
    DeliveredToExactMailbox {
        mailbox_address: String,
        quarantined: bool,
        priority: i8,
        semantic_route: Option<String>,
    },
    DeliveredToCatchallQuarantine {
        catchall_address: String,
    },
    RejectedFailClosed {
        reason: String,
    },
}

/// Resolves inbound delivery for `to_address` against the domain's rule-bearing mailboxes
/// (`qualia-client-core::domains::resolve_delivery` structural anti-spam invariant).
pub fn resolve_domain_mail_delivery(
    mailboxes: &[DomainMailboxAddress],
    to_address: &str,
    sender_verified_did: bool,
) -> DomainMailDeliveryOutcome {
    let normalized = to_address.trim().to_lowercase();
    let Some((local, domain)) = normalized.split_once('@') else {
        return DomainMailDeliveryOutcome::RejectedFailClosed {
            reason: format!("Malformed recipient address '{to_address}'"),
        };
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') {
        return DomainMailDeliveryOutcome::RejectedFailClosed {
            reason: format!("Recipient '{to_address}' lacks a valid dotted QDP domain"),
        };
    }

    if let Some(exact) = mailboxes
        .iter()
        .find(|m| m.full_address.eq_ignore_ascii_case(&normalized))
    {
        if !exact.enabled {
            return DomainMailDeliveryOutcome::RejectedFailClosed {
                reason: format!("Mailbox '{}' is disabled", exact.full_address),
            };
        }
        if exact.rules.require_verified_sender_did && !sender_verified_did {
            return DomainMailDeliveryOutcome::DeliveredToExactMailbox {
                mailbox_address: exact.full_address.clone(),
                quarantined: true,
                priority: exact.rules.priority,
                semantic_route: Some("quarantined:unverified-sender-on-verified-only-mailbox".to_string()),
            };
        }
        return DomainMailDeliveryOutcome::DeliveredToExactMailbox {
            mailbox_address: exact.full_address.clone(),
            quarantined: exact.rules.quarantine_by_default,
            priority: exact.rules.priority,
            semantic_route: exact.rules.semantic_route_agreement_id.clone(),
        };
    }

    if let Some(catchall) = mailboxes.iter().find(|m| {
        m.enabled
            && m.domain_name.eq_ignore_ascii_case(domain)
            && (m.kind == MailboxAddressKind::DeliberateCatchallQuarantine
                || m.local_part == "catchall"
                || m.local_part == "*")
    }) {
        return DomainMailDeliveryOutcome::DeliveredToCatchallQuarantine {
            catchall_address: catchall.full_address.clone(),
        };
    }

    DomainMailDeliveryOutcome::RejectedFailClosed {
        reason: format!(
            "Fail-closed: no minted mailbox or catchall surface for '{}' on domain '{}'",
            normalized, domain
        ),
    }
}
