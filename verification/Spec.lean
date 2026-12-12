module
prelude
public import Trusted.MirSemantics
@[expose] public section
namespace Spec
open Trusted.MirAst Trusted.MirSemantics

def call (primary approved isLocal manual : Bool) : Query :=
  { args := [.bool primary, .bool approved, .bool isLocal, .bool manual] }

def expected (primary approved isLocal manual : Bool) : TerminalOut :=
  .returned ⟨.bool (if manual then false else if primary then if isLocal then approved else false else false), ⟨[]⟩⟩

noncomputable def gate (p : Program) : Prop :=
  ∀ primary approved isLocal manual : Bool,
    let entry := entryProgForBody p 0
    let q := call primary approved isLocal manual
    SatisfiesPost entry q (fun out => out = expected primary approved isLocal manual) ∧
      (¬ Diverges entry q) ∧ Behavior entry q (expected primary approved isLocal manual)

noncomputable def specs : Specs := ⟨fun _ _ => True, gate⟩
end Spec
end
