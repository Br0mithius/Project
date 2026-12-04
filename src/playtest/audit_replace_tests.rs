//! Regression tests from the Forge cross-reference audit: doublers, counters, token replacement, enters-with counters, graveyard-exile replacement, regeneration, life-gain rules, P/T layer details.

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;
