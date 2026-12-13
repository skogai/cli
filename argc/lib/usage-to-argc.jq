# `usage generate json` -> argc comment tags, for a stub that only has to be read.
# Arguments: --arg name <module>. Output: tags, empty command functions, choice functions.
#
# Not translated, because argc has no word for it: hidden commands (dropped), conflicts/requires/
# groups, validate expressions, `complete run=` templates ({{ words }}), and a default together
# with computed choices. The real executable still enforces all of them.

def line: (. // "") | gsub("\\s+"; " ") | sub("^ "; "") | sub(" $"; "");
def ident: gsub("[^A-Za-z0-9]"; "_");
def quoted: tostring | if test("^[A-Za-z0-9._:/@%+-]+$") then . else "\"" + gsub("\""; "'") + "\"" end;
def notation($fallback): (. // $fallback) | gsub("[<>\\s]"; "") | if . == "" then $fallback else . end;

# What completes a value: {tag, fn} where fn is the body of a choice function, if one is needed.
def values($fn; $complete):
  (.choices // {}) as $c
  | if ($c.run // "") != "" then {tag: "[?`\($fn)`]", fn: "bash -c \($c.run | @sh)"}
    elif (($c.choices // []) | length) > 0 then
      if $c.strict == false or any(($c.details // [])[]; .help) then
        { tag: "[?`\($fn)`]",
          fn: ("printf '%b\\n' " + (
            [ if $c.details then $c.details[] | select(.hide | not) | .value + (if .help then "\\t" + (.help | line) else "" end)
              else $c.choices[] end | @sh ] | join(" "))) }
      else {choices: $c.choices} end
    elif ($complete.run // "") != "" and ($complete.run | contains("{{") | not) then
      { tag: "[?`\($fn)`]",
        fn: ("bash -c \($complete.run | @sh)"
          + (if $complete.descriptions then " | sed -E 's/^(([^:\\\\]|\\\\.)*):/\\1\\t/; s/\\\\:/:/g'" else "" end)) }
    else {} end;

def placeholder($complete; $name):
  ($complete.type_ // "") as $t
  | if $t | test("^(path|file)") then
      "FILE" + (($t | split(":")[1]) as $x | if $x then ":" + ($x | split(",") | map("." + .) | join(",")) else "" end)
    elif $t == "dir" then "DIR"
    else ($name | notation("VALUE")) end;

# name, modifier, value, env, notation, description: one parameter in argc's order.
def param($names; $path; $complete; $flag):
  . as $p
  | (if $flag then .arg else . end) as $v
  | ("_choice_" + (($path + [.name]) | map(ident) | join("_"))) as $fn
  | ($v | values($fn; $complete)) as $vals
  | ((.default // $v.default // []) | if type == "array" then .[0] else . end) as $default
  | (.var // false) as $many
  | (if ($v.double_dash // "") == "Automatic" and ($flag | not) then "~"
     elif $many and .required then "+" elif $many then "*"
     elif .required and $default == null then "!" else "" end) as $mod
  | ( $names
      + (if .require_equals then ":" else "" end) + $mod
      + (if $many and ($v.delimiter // "") != "" then $v.delimiter else "" end)
      + (if $vals.tag then $vals.tag
         elif $vals.choices then
           if $default != null and ($vals.choices | index($default))
           then "[=" + ([$default] + ($vals.choices - [$default]) | map(quoted) | join("|")) + "]"
           else "[" + ($vals.choices | map(quoted) | join("|")) + "]" end
         elif $default != null then "=" + ($default | quoted)
         else "" end)
      + (if (.env // "") | test("^[A-Z_]+$") then " $" + .env else "" end)
      + ((if $flag and ($v.value_names | length) > 1 then $v.value_names else [$v.name] end)
         | map(" <" + placeholder($complete; .) + ">") | if $flag then join("") else .[0] end)
      + "  " + (.help | line)
    ) as $text
  | {text: ("# @" + (if $flag then "option " else "arg " end) + $text), fn: (if $vals.fn then "\($fn)() { \($vals.fn); }" else null end)};

def flag($path; $completers):
  ([(.short[]? | "-" + .), (.long[]? | "--" + .)] | join(" ")) as $names
  | if $names == "" then empty
    elif .arg then param($names; $path; (.arg.complete // $completers[.arg.name | ascii_downcase] // {}); true)
    else {text: "# @flag \($names)\(if .var or .count then "*" else "" end)\(if (.env // "") | test("^[A-Z_]+$") then " $" + .env else "" end)  \(.help | line)"} end;

def command($path; $inherited; $title):
  . as $cmd
  | ($inherited + (.complete // {})) as $completers
  | [ (.flags[]? | select(.hide | not) | flag($path; $completers)),
      (.args[]? | select(.hide | not)
        | .name |= (ident)
        | param(.name; $path; (.complete // $completers[.name | ascii_downcase] // {}); false)) ] as $params
  | ( "# @\(if ($path | length) == 0 then "describe" else "cmd" end) \($title | line)",
      (if (.aliases // [] | length) > 0 and ($path | length) > 0 then "# @alias \(.aliases | join(","))" else empty end),
      (if .effect then "# @meta effect \(.effect)" else empty end),
      $params[].text,
      # The trailing underscore is argc's own convention: the command is `read`, the function
      # is not, so the builtins argc's runtime uses stay builtins.
      (if ($path | length) == 0 then "main() { :; }" else "\($path | map(. + "_") | join("::"))() { :; }" end),
      ($params[].fn // empty),
      "",
      (.subcommands // {} | to_entries[] | select(.value.hide | not)
        | .key as $k | .value | command($path + [$k]; $completers; .help)));

. as $spec
| (if .cmd.subcommands[$name] then .cmd.subcommands[$name] else .cmd end) as $cmd
| $cmd | command([]; ($spec.complete // {}); (.help // $spec.about // "External command"))
