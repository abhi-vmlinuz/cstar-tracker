# fish completion for cstar-tracker
# Installed as <prefix>/share/fish/vendor_completions.d/cstar-tracker.fish

function __fish_cstar_tracker_no_subcommand
    for arg in (commandline -opc)
        if contains -- $arg init import edit help version
            return 1
        end
    end
    return 0
end

complete -c cstar-tracker -f

# Subcommands
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -a init -d 'Create config, seed CSV and templates'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -a import -d 'Load students from CSV/TSV into the seed'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -a edit -d 'Edit the student seed in a TUI'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -a help -d 'Show help'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -a version -d 'Show version'

# Global flags
complete -c cstar-tracker -s h -l help -d 'Show help'
complete -c cstar-tracker -s V -l version -d 'Show version'

# Run options (no subcommand)
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -l config -r -F -d 'Config file'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -l date -r -d 'Report date, YYYY-MM-DD'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -l absent -r -d 'Comma-separated absent names'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -l absent-file -r -F -d 'Markdown list of absentees'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -l dry-run -d 'Print the plan only'
complete -c cstar-tracker -n __fish_cstar_tracker_no_subcommand -l force -d 'Overwrite existing reports'

# init
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l config -r -F -d 'Where to write the config'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l workspace -r -a '(__fish_complete_directories)' -d 'Workspace directory'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l from-csv -r -F -d 'Import a seed CSV'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l from-tsv -r -F -d 'Import a seed TSV'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l college -r -d 'Header college line'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l department -r -d 'Header department line'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l batch -r -d 'Batch printed on the form'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l semester -r -d 'Semester printed on the form'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l cohort -r -d 'KEY:LABEL:PREFIX, give twice'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l force -d 'Overwrite an existing config'
complete -c cstar-tracker -n '__fish_seen_subcommand_from init' -l force-templates -d 'Overwrite installed templates'

# import
complete -c cstar-tracker -n '__fish_seen_subcommand_from import' -l config -r -F -d 'Config file'
complete -c cstar-tracker -n '__fish_seen_subcommand_from import' -F

# edit
complete -c cstar-tracker -n '__fish_seen_subcommand_from edit' -l config -r -F -d 'Config file'
