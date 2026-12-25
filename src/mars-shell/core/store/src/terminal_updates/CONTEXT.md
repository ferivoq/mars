# AUR updates in the terminal (`mars-store update-aur`)

- `mars-store update-aur` is the last step of `mars-update`: it lists what `aur::waiting` found,
  asks what to show and what to update, and runs `store-helper update-built` through `sudo`. With
  no terminal on stdin or stdout it only lists. Exit 1 means it has said itself what went wrong;
  `mars-update` warns only about other failures, and never fails for either. Its log lines go to
  stderr, which `mars-update` points at its log.
- `sudo -k` with a command asks for the password whatever is cached and keeps none, so building
  what the AUR sent never rides on the password given for the system. sudo's exit 1 with no
  `started` line is a password not given or an account sudoers doesn't list: sudo has said which.
- Enter at both questions updates every app, marked ones too: people know it from yay. A number left
  out also leaves out the updates that build that app, with a line saying so.
- The helper's stdin is a pipe held open to the end, for `cancel`. It must stay a pipe: sudo puts
  the terminal in raw mode for a command that reads it, and Ctrl+C would no longer arrive here.
- Ctrl+C reaches every process on the terminal at once. This one takes it (at a question it
  leaves the apps, during the job it sends `cancel` and waits for the helper's end), the helper
  ignores it, and `mars-update` ignores it for this step. One that lands just before the helper's
  job starts can end it with neither `done` nor `failed`: nothing has changed then.
- Input typed before a question is thrown away: an Enter pressed during the upgrade would
  otherwise skip the review and choose every app.
- What was updated is read from pacman's database after the job, not from the job's `not_built`,
  so the versions shown are the ones installed (a `-git` package's is only known once built).
