//! Regression tests from the Forge cross-reference audit: casting costs, free casts, cleanup, extra main phases, mana pools, summoning-sick lands.

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;
