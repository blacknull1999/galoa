/- Xuất mọi khai báo của một mô-đun ra tệp: cây biểu thức dùng chung nút (dòng `E`), khai báo (dòng `D`),
   và khai báo ở ngoài mà nó nhắc tới (dòng `X`). Phần Rust đọc tệp này để khử lặp, dựng đồ thị và so phát biểu. -/
import Lean
import Lean.Replay
open Lean Meta

namespace GaloaExport
structure St where
  seen : Std.HashMap Expr Nat := {}
  out : Array String := #[]
abbrev M := StateRefT St MetaM

def lvl : Level → String
  | .zero => "0" | .succ l => s!"S({lvl l})" | .max a b => s!"M({lvl a},{lvl b})" | .imax a b => s!"I({lvl a},{lvl b})"
  | .param n => n.toString | .mvar _ => "?"
def lvls (l : List Level) : String := ",".intercalate (l.map lvl)

partial def put (e : Expr) : M Nat := do
  if let .mdata _ b := e then return ← put b
  if let some i := (← get).seen[e]? then return i
  let s ← match e with
    | .bvar i => pure s!"B\t{i}"
    | .sort l => pure s!"S\t{lvl l}"
    | .const n l => pure s!"C\t{n}\t{lvls l}"
    | .app f a => do let f ← put f; let a ← put a; pure s!"A\t{f}\t{a}"
    | .lam _ t b _ => do let t ← put t; let b ← put b; pure s!"L\t{t}\t{b}"
    | .forallE _ t b _ => do let t ← put t; let b ← put b; pure s!"F\t{t}\t{b}"
    | .letE _ t v b _ => do let t ← put t; let v ← put v; let b ← put b; pure s!"T\t{t}\t{v}\t{b}"
    | .lit (.natVal n) => pure s!"N\t{n}"
    | .lit (.strVal s) => pure s!"R\t{(toJson s).compress}"
    | .proj n i b => do let b ← put b; pure s!"P\t{n}\t{i}\t{b}"
    | _ => pure "?"
  modifyGet fun st => (st.out.size, { seen := st.seen.insert e st.out.size, out := st.out.push ("E\t" ++ s) })

/-- Tham số vũ trụ đổi thành số thứ tự, để hai phát biểu chỉ khác tên tham số vẫn là một. -/
def plain (c : ConstantInfo) (e : Expr) : Expr :=
  e.instantiateLevelParams c.levelParams ((List.range c.levelParams.length).map fun i => .param (.mkSimple s!"u{i}"))

def kind (env : Environment) (n : Name) : ConstantInfo → MetaM String
  | .thmInfo _ => pure "theorem" | .axiomInfo _ => pure "axiom" | .opaqueInfo _ => pure "opaque" | .quotInfo _ => pure "quot"
  | .ctorInfo _ => pure "ctor" | .recInfo _ => pure "rec"
  | .inductInfo _ => pure (if isClass env n then "class" else if isStructure env n then "structure" else "inductive")
  | .defnInfo _ => do if ← isInstance n then pure "instance" else pure (if isClass env n then "class" else "def")

def shown (n : Name) : MetaM String := do
  try return (← PrettyPrinter.ppSignature n).fmt.pretty 88 catch _ => return n.toString

/-- Mọi khai báo của mô-đun, và tên những thứ ở ngoài mà chúng nhắc tới. -/
def collect (env : Environment) (idx : Option ModuleIdx) (names : Array Name) : M (Array String × Std.HashSet Name) := do
  let mut rows : Array String := #[]
  let mut far : Std.HashSet Name := {}
  for n in names do
    let some c := env.find? n | continue
    let body := c.value? (allowOpaque := true)
    let t ← put (plain c c.type)
    let v ← match body with | some v => some <$> put (plain c v) | none => pure none
    let tu := c.type.getUsedConstants
    let vu := match c with | .inductInfo i => i.ctors.toArray | _ => body.elim #[] (·.getUsedConstants)
    for u in tu ++ vu do if env.getModuleIdxFor? u != idx then far := far.insert u
    let r ← findDeclarationRanges? n
    let ax ← collectAxioms n
    rows := rows.push <| "D\t" ++ (Json.mkObj [("name", toJson n.toString), ("kind", toJson (← kind env n c)), ("type", toJson t), ("value", toJson v),
      ("aux", toJson ((privateToUserName n).isInternalDetail || r.isNone)), ("levels", toJson c.levelParams.length), ("from", toJson (r.elim 0 (·.range.pos.line))), ("to", toJson (r.elim 0 (·.range.endPos.line))),
      ("types", toJson (tu.map toString)), ("values", toJson (vu.map toString)), ("axioms", toJson (ax.map toString)), ("sig", toJson (← shown n)), ("doc", toJson ((← findDocString? env n).getD ""))]).compress
  return (rows, far)

def save (env : Environment) (idx : Option ModuleIdx) (names : Array Name) (path : String) : MetaM Unit := do
  let ((rows, far), st) ← (collect env idx names : M _).run {}
  let mut out := st.out ++ rows
  for n in far do
    let some c := env.find? n | continue
    let m := (env.getModuleIdxFor? n).elim "" fun i => (env.header.moduleNames[i.toNat]!).toString
    out := out.push <| "X\t" ++ (Json.mkObj [("name", toJson n.toString), ("kind", toJson (← kind env n c)), ("mod", toJson m), ("sig", toJson (← shown n)), ("doc", toJson ((← findDocString? env n).getD ""))]).compress
  IO.FS.writeFile path ("\n".intercalate out.toList)

def run (mod : Name) (path : String) : MetaM Unit := do
  let env ← getEnv
  let some idx := env.getModuleIdx? mod | throwError "missing module"
  save env (some idx) env.header.moduleData[idx.toNat]!.constNames path

/-- Lần kiểm độc lập: đọc tệp `.olean` rồi cho nhân Lean kiểm lại từng khai báo từ đầu, không tin phần biên dịch. -/
def recheck (olean path : String) : MetaM Unit := do
  let (d, _) ← readModuleData olean
  let mut m : Std.HashMap Name ConstantInfo := {}
  for n in d.constNames, c in d.constants do m := m.insert n c
  let env ← (← getEnv).replay m
  withEnv env <| save env none d.constNames path

/- Tiến trình chờ sẵn: Mathlib chỉ nạp một lần, mỗi dòng vào là một đoạn mã, mỗi dòng ra là câu trả lời.
   Đoạn nào cũng bắt đầu lại từ môi trường gốc nên không đoạn nào ảnh hưởng đoạn khác. -/
def answer (base : Environment) (q : Json) : IO Json := do
  let get (k : String) := (q.getObjValAs? String k).toOption.getD ""
  let opts := ({} : Options).setBool `autoImplicit false
  let st ← Elab.IO.processCommands (Parser.mkInputContext (get "code") "Sol") {} (Elab.Command.mkState base {} opts)
  let cs := st.commandState
  let msgs ← cs.messages.toList.mapM fun m => do
    pure <| Json.mkObj [("line", toJson m.pos.line), ("level", toJson (match m.severity with | .error => "error" | .warning => "warning" | .information => "info")), ("text", toJson (← m.data.toString))]
  let mut err := ""
  if get "out" != "" && !cs.messages.hasErrors then
    let names := cs.env.constants.map₂.foldl (fun a n _ => a.push n) #[]
    let r ← ((save cs.env none names (get "out")).run'.toIO { fileName := "Sol", fileMap := default, options := opts } { env := cs.env }).toBaseIO
    if let .error e := r then err := toString e
  return Json.mkObj [("msgs", toJson msgs), ("error", toJson err)]

partial def loop (base : Environment) : IO Unit := do
  let l ← (← IO.getStdin).getLine
  if l.isEmpty then return
  let q := (Json.parse l).toOption.getD .null
  let a ← try answer base q catch e => pure (Json.mkObj [("error", toJson (toString e))])
  let o ← IO.getStdout
  o.putStrLn ((a.setObjVal! "id" (q.getObjValD "id")).compress)
  o.flush
  loop base

/-- Chạy ở luồng riêng, vì lúc biên dịch Lean giữ mất đường vào ra của luồng chính. -/
def serve : CoreM Unit := do
  let env ← getEnv
  let t ← IO.asTask (prio := .dedicated) (loop env)
  discard <| IO.wait t
end GaloaExport
