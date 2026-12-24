# A small repository to work in, whose agent is a script: sh project.sh <folder>
set -e
rm -rf "$1"
mkdir -p "$1/packages"
cd "$1"
cat > factory.toml <<'END'
[project]
name = "Greeter"
[agent.script]
run = "sh agent.sh"
[process.change]
steps = ["build", "approve", "land"]
[step.build]
does = "agent"
role = "role.md"
gives = "change:written"
[step.approve]
about = "Read what it says."
does = "human"
gives = "change:approved"
back = "build"
[step.land]
does = "command"
run = "swarmit land"
gives = "change:landed"
back = "build"
END
cat > agent.sh <<'END'
task=$(cat)
word=hello
case "$task" in *"Say goodbye"*) word=goodbye ;; esac
echo "I will write $word."
echo "$word" > greeting.txt
echo "The greeting is $word."
echo "RESULT: passed"
END
echo "Write a greeting." > role.md
git init -q -b main
git config user.name Ada
git config user.email ada@example.com
git config commit.gpgsign false
git add -A
git commit -q -m Start
