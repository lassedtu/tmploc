# GitHub extension

This extension shows GitHub notifications, pull requests and
repositories in tmploc. It uses the GitHub CLI and its login, so tmploc
does not keep a token.

## Requirements

- The GitHub CLI (`gh`). Run `gh auth login` one time.
- `jq`.

## Installation

```sh
cp -r extensions/github ~/.config/tmploc/extensions/
tmploc reload
```

## Use

| Query           | Results                                                              |
| --------------- | -------------------------------------------------------------------- |
| `gh `           | Unread notifications, pull requests that wait for your review, and your open pull requests. |
| `gh OWNER/REPO` | The repository, and repositories that match.                         |
| `gh TEXT`       | Repositories that match, and a search on github.com.                 |

Enter opens the result in the browser. The action panel can copy the
URL.

The commands "GitHub Notifications" and "GitHub Pull Requests" open
these pages.

GitHub permits only a small number of searches each minute. The
extension starts a search only after you stop typing for 0.5 seconds.
