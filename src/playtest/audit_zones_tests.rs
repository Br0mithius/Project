//! Regression tests from the Forge cross-reference audit: simultaneous deaths, token-copy dies triggers, legend rule, commander zone choice, blink of commanders, SBAs (empty library, attachments, sagas).

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;
