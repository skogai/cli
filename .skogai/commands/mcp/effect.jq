# The effect of one command line. Input: `usage explain --format json`; $spec: `usage generate json`.
# The highest of the command's own, those of the flags and arguments given, and, when words were
# bound as plain arguments of a command that has subcommands, everything below it: `fj repo labels
# <repo> delete <id>` parses as `labels`, which by itself only reads. Undeclared is "unknown".
def rank: {"read": 0, "write": 1, "destructive": 2, "unknown": 3}[.];
def own: .effect // "unknown";
def subtree: own, ((.subcommands // {})[] | subtree);

[.values[] | select(any(.origins[]; .kind != "default"))] as $given
| (reduce .command[1:][] as $w ({cmd: $spec[0].cmd, flags: ($spec[0].cmd.flags // [])};
    .cmd = .cmd.subcommands[$w] | .flags += (.cmd.flags // []))) as $at
| [ ($at.cmd | own),
    ($given[] | select(.kind == "flag" and .value != "false") | .name as $n
      | $at.flags[] | select(.name == $n) | .effect // empty),
    ($given[] | select(.kind == "arg") | .name as $n
      | ($at.cmd.args // [])[] | select(.name == $n) | .effect // empty),
    (if ($at.cmd.subcommands // {}) != {} and any($given[]; .kind == "arg")
      then $at.cmd | subtree else empty end) ]
| max_by(rank)
