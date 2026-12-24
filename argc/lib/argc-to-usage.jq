# `argc --argc-export` -> usage KDL.
# Arguments: --arg name <module> for one `cmd <name>`, or "" for a whole spec.
#
# Computed choices become `complete run="skogai __complete argc …"`, so argc still answers them.
# Not translated: prefix options (-D-*), hooks, require-tools and dotenv, which usage has no
# node for. argc validates computed choices as well as completing them; here they only complete.

include "effects";

def kdl: tostring | @json;
def prop($key; $value): if $value == null or $value == "" then "" else " \($key)=\($value | kdl)" end;
def on($key; $test): if $test then " \($key)=#true" else "" end;
def line: (. // "") | tostring | split("\n")[0];
def indent: map("    " + .);
def block($head): if length == 0 then [$head] else [$head + " {"] + indent + ["}"] end;

def completer:
  if $name == "" then "skogai usage --complete {% for word in words %}{{ word | shell_quote }} {% endfor %}"
  else "skogai __complete argc --module \($name) -- {{ words | shell_join }}" end;

def path_type: (. // "") | ascii_upcase
  | if test("DIR|FOLDER") then "dir"
    elif test("^(FILE|PATH):") then "path:" + (split(":")[1] | ascii_downcase | split(",") | map(ltrimstr(".")) | join(","))
    elif test("FILE|PATH") then "file" else null end;

def value_children($notation):
  if .choice.type == "Values" then ["choices " + (.choice.data | map(kdl) | join(" "))]
  elif .choice.type == "Fn" then ["complete run=\(completer | kdl) descriptions=#true"]
  elif ($notation | path_type) then ["complete type=\($notation | path_type | kdl)"]
  else [] end;

def default_prop: if .default.type == "Value" then prop("default"; .default.value) else "" end;

def flag($global):
  .notations as $n
  | (.names | map(select(test("^--?[A-Za-z0-9]")))) as $names
  | if ($names | length) == 0 or .prefixed or .inherited or (.id == "help" or .id == "version") and .flag then empty
    elif .flag then
      "flag \($names | join(" ") | kdl)" + on("count"; .multiple_occurs) + on("global"; $global)
        + prop("env"; .env) + prop("help"; .describe | line)
    else
      . as $p
      | ($n | map(ascii_downcase | split(":")[0] | gsub("[^a-z0-9_-]"; "-"))) as $labels
      | (value_children($n[0])) as $inner
      | (($inner | block("arg \($labels | map("<\(.)>") | join(" ") | kdl)"
            + (if ($labels | length) > 1 then " var_min=\($labels | length) var_max=\($labels | length)" else "" end)))) as $arg
      | ($arg | block("flag \($names | join(" ") | kdl)"
          + on("required"; $p.required) + on("var"; $p.multiple_occurs) + on("global"; $global)
          + prop("delimiter"; $p.delimiter) + on("require_equals"; $p.assigned)
          + ($p | default_prop) + prop("env"; $p.env) + prop("help"; $p.describe | line)))[]
    end;

def arg:
  . as $p
  | (if .required then "<\(.id)>" else "[\(.id)]" end) as $shape
  | (value_children(.notation) | block("arg \($shape | kdl)"
      + on("var"; $p.multiple) + prop("delimiter"; $p.delimiter)
      + (if $p.terminated then " double_dash=\"automatic\"" else "" end)
      + ($p | default_prop) + prop("env"; $p.env) + prop("help"; $p.describe | line)))[];

def effect: .metadata.effect as $e | if $e then " effect=\($e)" else "" end;

def long: (.describe // "") as $d
  | ($d | split("\n") | .[1:] | join("\n") | ltrimstr("\n")) as $rest
  | if $rest == "" then [] else ["long_help \($d | kdl)"] end;

def body($global):
  def command:
    . as $c
    | ((if (.aliases | length) > 0 then ["alias \(.aliases | map(kdl) | join(" "))"] else [] end) + long
       + [ (.flag_options[] | flag(false)), (.positionals[] | arg), (.subcommands[] | command) ])
    | block("cmd \($c.name | kdl)" + prop("help"; $c.describe | line) + ($c | effect)
        + on("subcommand_required"; ($c.subcommands | length) > 0 and $c.command_fn == null and $c.default_subcommand == null))[];
  if $global == null then command
  else (.flag_options[] | flag($global)), (.positionals[] | arg), (.subcommands[] | command) end;

with_effects | if $name != "" then .name = $name | .aliases = [] | body(null)
else
  "name \(.name | kdl)", "bin \(.name | kdl)", "version \((.version // "0.0.0") | kdl)", "about \(.describe | line | kdl)",
  (if .metadata.symbol then (.metadata.symbol | capture("^(?<sigil>[+@])(?<id>[A-Za-z0-9_-]+)"))
     | "// \(.sigil)\(.id) picks a module layer; a sigil arg would sit before the command, where usage does not allow one"
   else empty end),
  ((.metadata // {} | has("inherit-flag-options")) as $shared | body($shared)),
  "mount run=\"skogai module kdl --all\" synopsis=\"[COMMAND] [ARGS]…\"",
  (([0, "Success, or pure check produced a verdict"], [1, "Runtime or tool error"],
    [2, "Usage error, bad arguments, or unknown command"], [3, "Policy, contract, or strict check rejection"],
    [4, "Filesystem IO or atomic apply failure"]) | "exit_code \(.[0]) \(.[1] | kdl)")
end
