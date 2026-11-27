Git interface To-DO:

Git commit/stage flow:
    No changes staged -> Click commit -> Stages all changes and commits with message
    Any changes stages -> Click commit -> Only commits stages changes
(This is a pretty much expected flow, but just so i dont get things mixed up)

- [ ] Set up a Rust helper to run Git commands.
- [ ] Detect the current workspace's repository.
- [ ] Get staged, unstaged, untracked, and conflicted files.
- [ ] Refresh status when files or repository state change.
- [ ] Show change indicators in the file explorer.
- [ ] Open diffs for staged and unstaged changes.
- [ ] Wire up staging and unstaging files.
- [ ] Wire up committing with a message.
- [ ] Load branches into the dropdown and handle switching.
- [ ] Connect the create branch modal.
- [ ] Add remote publishing and upstream tracking.
- [ ] Add fetch, pull, and push.
- [ ] Load commit history and draw the branch graph.
- [ ] Show merge conflicts and let users mark them resolved.
- [ ] Handle errors, authentication, and operation progress.
- [ ] Prevent conflicting Git operations from running together.