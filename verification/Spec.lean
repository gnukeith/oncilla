module
prelude
public import Trusted.MirSemantics
@[expose] public section
namespace Spec
open Trusted.MirAst Trusted.MirSemantics

abbrev Policy := Bool → Bool → Bool → Bool → Bool

def dispatch (primary approved isLocal manual : Bool) : Bool :=
  if manual then false else if primary then if isLocal then approved else false else false

def approve (sameRequest samePanel sameModel busy : Bool) : Bool :=
  if busy then false else if sameRequest then if samePanel then sameModel else false else false

def delegate (scheduled self hosted peerHosted : Bool) : Bool :=
  if scheduled then false else if self then false else if hosted then peerHosted else !peerHosted

def task (wasHosted hosted hadSearch search : Bool) : Bool :=
  if wasHosted != hosted then false else if search then hadSearch else true

def position (scheduled search sameBot sameChat : Bool) : Bool :=
  if scheduled then false else if search then if sameBot then sameChat else false else false

def draft (sameBot sameChat sameProvider sameSearch : Bool) : Bool :=
  if sameBot then if sameChat then if sameProvider then sameSearch else false else false else false

def call (a b c d : Bool) : Query :=
  { args := [.bool a, .bool b, .bool c, .bool d] }

def expected (allowed : Bool) : TerminalOut :=
  .returned ⟨.bool allowed, ⟨[]⟩⟩

noncomputable def rule (p : Program) (id : Nat) (f : Policy) : Prop :=
  ∀ a b c d : Bool,
    let entry := entryProgForBody p id
    let q := call a b c d
    let result := expected (f a b c d)
    SatisfiesPost entry q (fun out => out = result) ∧
      (¬ Diverges entry q) ∧ Behavior entry q result

noncomputable def gate (p : Program) : Prop :=
  p.bodies.map Body.identity = [
    "rust-path-v1::may_dispatch", "rust-path-v1::may_approve", "rust-path-v1::may_delegate",
    "rust-path-v1::may_run_task", "rust-path-v1::may_share_position",
    "rust-path-v1::may_restore_draft"] ∧
  rule p 0 dispatch ∧ rule p 1 approve ∧ rule p 2 delegate ∧ rule p 3 task ∧ rule p 4 position ∧ rule p 5 draft

noncomputable def specs : Specs := ⟨fun _ _ => True, gate⟩
end Spec
end
