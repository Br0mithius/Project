//! Regression tests from the Forge cross-reference audit: combat (damage steps, eliminated players, goad, attack taxes, blocking, removal from combat, infect/wither).

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;
