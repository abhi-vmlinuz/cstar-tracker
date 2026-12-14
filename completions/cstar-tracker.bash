# bash completion for cstar-tracker
# Installed as <prefix>/share/bash-completion/completions/cstar-tracker

_cstar_tracker() {
    local cur prev subcommand
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"

    case "$prev" in
        --config|--from-csv|--from-tsv|--absent-file)
            COMPREPLY=( $(compgen -f -- "$cur") )
            return 0
            ;;
        --workspace)
            COMPREPLY=( $(compgen -d -- "$cur") )
            return 0
            ;;
    esac

    if (( COMP_CWORD == 1 )); then
        COMPREPLY=( $(compgen -W "init import edit help version -h --help -V --version" -- "$cur") )
        return 0
    fi

    subcommand="${COMP_WORDS[1]}"
    case "$subcommand" in
        init)
            COMPREPLY=( $(compgen -W "--config --workspace --from-csv --from-tsv --college --department --batch --semester --cohort --force --force-templates" -- "$cur") )
            ;;
        import)
            if [[ "$cur" == -* ]]; then
                COMPREPLY=( $(compgen -W "--config" -- "$cur") )
            else
                COMPREPLY=( $(compgen -f -- "$cur") )
            fi
            ;;
        edit)
            COMPREPLY=( $(compgen -W "--config" -- "$cur") )
            ;;
        *)
            COMPREPLY=( $(compgen -W "--config --date --absent --absent-file --dry-run --force" -- "$cur") )
            ;;
    esac
    return 0
}

complete -F _cstar_tracker cstar-tracker
