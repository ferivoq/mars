autoload -U colors && colors
setopt prompt_subst appendhistory hist_ignore_all_dups interactive_comments
HISTSIZE=5000
SAVEHIST=5000
HISTFILE=~/.zsh_history
bindkey -e
bindkey '^[[H' beginning-of-line
bindkey '^[[F' end-of-line
bindkey '^[[3~' delete-char
bindkey '^[[1;5C' forward-word
bindkey '^[[1;5D' backward-word
autoload -Uz compinit 2>/dev/null && compinit -C -d /tmp/.zcompdump 2>/dev/null
export TERM=xterm-256color LANG=C.UTF-8 EDITOR=nano PAGER=less
alias ls='ls --color=auto'
alias ll='ls -lh'
alias la='ls -A'
alias grep='grep --color=auto'
alias neofetch=fastfetch
PROMPT='%(?:%{$fg_bold[green]%}➜ :%{$fg_bold[red]%}➜ ) %{$fg[cyan]%}%c%{$reset_color%} '
sudo() { local -x MARS_ROOT=1; "$@" }
pacman() { sh ~/.mars-pacman "$@" }
yay() { MARS_AS=yay sh ~/.mars-pacman "$@" }
command_not_found_handler() {
  if grep -q "^$1"$'\t' ~/.mars-installed 2>/dev/null; then
    print -u2 "$1 is installed, but apps don't open from this browser's terminal."
  else
    print -u2 "zsh: command not found: $1"
  fi
  return 127
}
