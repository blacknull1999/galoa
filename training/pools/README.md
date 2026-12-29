# Pools

Each line is one place in a Lean proof: the goal, the original text, and the result of every tactic of the menu.

## Published pools

The nine files in this folder are unchanged copies from [paulibo/lean-proof-compression](https://huggingface.co/datasets/paulibo/lean-proof-compression) (LeanPolish), `experiments/complete_pools_ranker.tar.gz`, released under Apache 2.0. The authors state that Mathlib proofs keep their Apache 2.0 license and that Goedel-Workbook proofs keep their upstream license.

- Training: `goedel_train`, `goedel_train_c`, `goedel_train_d`, `mathlib_train`
- Validation: `goedel_val`
- Held out: `cm_minif2f`, `cm_putnam_verified`, `cm_axiom`, `mathlib_heldout_sub3000`

## Unseen pools

The files in `unseen` were made from the Mathlib repository (Apache 2.0) with Lean 4.35.0. Goals that also occur in the published pools were left out. Do not train on them.

- `archive`: 3,276 places from Archive, 678 with a usable tactic
- `mathlib_unused`: 6,985 places from Mathlib files outside the published pools, 1,140 with a usable tactic

The menu leaves out `simp?` here. A tactic counts as usable when it closes the goal and is shorter than the original text.

## Use

    cargo run -- train --reader liquid --goal energy --unit char --data pools
    cargo run -- test models/liquid-energy-192-2 --unit char --data pools
    cargo run -- order models/liquid-energy-192-2 pools/unseen/archive.jsonl.gz --unit char
