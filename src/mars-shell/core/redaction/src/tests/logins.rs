use super::*;

fn assert_hidden(redaction: &Redaction, pairs: &[(&str, &str)]) {
    for (said, hidden) in pairs {
        assert_eq!(redaction.redact(said), *hidden, "{said}");
    }
}

#[test]
fn sign_in_lines_lose_the_people_they_name() {
    assert_hidden(
        &alice(),
        &[
            (
                "sudo:    alice : TTY=pts/0 ; PWD=/home/alice ; USER=root ; COMMAND=/usr/bin/pacman -Syu",
                "sudo:    <user> : TTY=pts/0 ; PWD=/home/<user> ; USER=root ; COMMAND=/usr/bin/pacman <arguments>",
            ),
            (
                "sudo: alice : a password is required ; PWD=/home/alice/work ; USER=root ; COMMAND=/usr/bin/true",
                "sudo: <user> : a password is required ; PWD=/home/<user>/work ; USER=root ; COMMAND=/usr/bin/true",
            ),
            (
                "sudo: pam_unix(sudo:session): session opened for user root(uid=0) by alice(uid=1000)",
                "sudo: pam_unix(sudo:session): session opened for user root(uid=0) by <user>(uid=1000)",
            ),
            (
                "su: FAILED SU (to alice) alice on pts/1",
                "su: FAILED SU (to <user>) <user> on pts/1",
            ),
            (
                "su: pam_unix(su:auth): authentication failure; logname=alice uid=1000 euid=0 tty=/dev/pts/1 ruser=alice rhost=  user=root",
                "su: pam_unix(su:auth): authentication failure; logname=<user> uid=1000 euid=0 tty=/dev/pts/1 ruser=<user> rhost=  user=root",
            ),
            (
                "sshd: Accepted publickey for alice from 203.0.113.7 port 50122 ssh2",
                "sshd: Accepted publickey for <user> from <ip> port 50122 ssh2",
            ),
            (
                "systemd-logind: New session '3' of user 'alice' with class 'user' and type 'wayland'.",
                "systemd-logind: New session '3' of user '<user>' with class 'user' and type 'wayland'.",
            ),
            (
                "systemd-logind: New session 3 of user alice.",
                "systemd-logind: New session 3 of user <user>.",
            ),
            (
                "polkitd: Operator of unix-session:2 FAILED to authenticate to gain authorization for unix-process:4242:99 [zsh] (owned by unix-user:alice)",
                "polkitd: Operator of unix-session:2 FAILED to authenticate to gain authorization for unix-process:4242:99 [zsh] (owned by unix-user:<user>)",
            ),
        ],
    );
}

#[test]
fn a_login_nobody_has_is_hidden_by_the_word_before_it() {
    assert_hidden(
        &Redaction::new(&PrivateWords::default(), KEPT),
        &[
            (
                "sshd: Invalid user bob from 203.0.113.7 port 50122",
                "sshd: Invalid user <user> from <ip> port 50122",
            ),
            (
                "sshd: Failed password for invalid user bob from 2001:db8::7 port 22 ssh2",
                "sshd: Failed password for invalid user <user> from <ip> port 22 ssh2",
            ),
            (
                "pam_unix(sshd:auth): authentication failure; logname= uid=0 ruser= rhost=203.0.113.7  user=bob",
                "pam_unix(sshd:auth): authentication failure; logname= uid=0 ruser= rhost=<ip>  user=<user>",
            ),
            ("op=PAM acct=\"bob\" exe", "op=PAM acct=\"<user>\" exe"),
            (
                "user=root user=1000 user=\"\"",
                "user=root user=1000 user=\"\"",
            ),
            ("the user is invalid", "the user is invalid"),
        ],
    );
}

#[test]
fn only_the_program_of_a_command_stays_and_the_next_line_does_too() {
    assert_hidden(
        &alice(),
        &[
            (
                "COMMAND=/usr/bin/curl -u bob:hunter2 example.org\nnext line",
                "COMMAND=/usr/bin/curl <arguments>\nnext line",
            ),
            (
                "COMMAND=/usr/bin/curl <arguments>",
                "COMMAND=/usr/bin/curl <arguments>",
            ),
            ("a COMMAND was run", "a COMMAND was run"),
        ],
    );
}
