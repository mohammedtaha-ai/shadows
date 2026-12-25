#!/bin/sh
# Stands in for GitHub's `gh`: it answers from the files beside it. `remote.git` is the
# repository "on GitHub"; `checks` holds what statusCheckRollup says, `comments` the review
# comments, `log` the failed job's log. It writes `pr` (number, head, base), `body` and `calls`.
here=$(cd "$(dirname "$0")" && pwd)
echo "$*" >> "$here/calls"
remote="$here/remote.git"
flag() { # the value after the flag named $1
    want=$1; shift
    while [ $# -gt 0 ]; do [ "$1" = "$want" ] && { echo "$2"; return; }; shift; done
}
state() { cat "$here/state" 2>/dev/null || echo OPEN; }
case "$1 $2" in
"auth status") exit 0 ;;
"pr list") [ -f "$here/pr" ] && [ "$(state)" = OPEN ] && echo '[{"number":7}]' || echo '[]' ;;
"pr create")
    flag --head "$@" > "$here/pr"; flag --base "$@" > "$here/base"
    flag --title "$@" > "$here/title"; cp "$(flag --body-file "$@")" "$here/body"
    echo "https://github.com/acme/shop/pull/7" ;;
"pr view")
    head=$(git --git-dir "$remote" rev-parse "refs/heads/$(cat "$here/pr")")
    tip=$(git --git-dir "$remote" rev-parse "refs/heads/$(cat "$here/base")")
    can=CONFLICTING
    git --git-dir "$remote" merge-tree --write-tree "$tip" "$head" >/dev/null && can=MERGEABLE
    checks=$(cat "$here/checks.$head" 2>/dev/null || cat "$here/checks" 2>/dev/null || echo '[]')
    merged=null; [ -f "$here/merged" ] && merged="{\"oid\":\"$(cat "$here/merged")\"}"
    printf '{"number":7,"url":"https://github.com/acme/shop/pull/7","title":"%s","state":"%s",' \
        "$(cat "$here/title")" "$(state)"
    printf '"headRefOid":"%s","mergeable":"%s","mergeCommit":%s,' "$head" "$can" "$merged"
    printf '"statusCheckRollup":%s,"comments":[],"reviews":[]}\n' "$checks" ;;
"pr merge")
    head=$(git --git-dir "$remote" rev-parse "refs/heads/$(cat "$here/pr")")
    base=$(cat "$here/base"); tip=$(git --git-dir "$remote" rev-parse "refs/heads/$base")
    tree=$(git --git-dir "$remote" merge-tree --write-tree "$tip" "$head") || exit 1
    new=$(git --git-dir "$remote" -c user.name=GitHub -c user.email=gh@localhost \
        commit-tree "$tree" -p "$tip" -p "$head" -m "Merge pull request #7")
    git --git-dir "$remote" update-ref "refs/heads/$base" "$new"
    echo "$new" > "$here/merged"; echo MERGED > "$here/state" ;;
"run view") cat "$here/log" ;;
"api --hostname")
    case "$4" in
    */comments*) cat "$here/comments" 2>/dev/null || echo '[]' ;;
    */check-runs*) echo '{"check_runs":[]}' ;;
    esac ;;
*) echo "fake gh: unknown $*" >&2; exit 1 ;;
esac
