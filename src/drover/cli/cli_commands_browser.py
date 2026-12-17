"""dr browser: an agent looks at and drives the Browser page of its space in the Drover desktop window.

The daemon forwards each request to the Electron window (methods/browser_agent.rs), which runs it on the real page.
Use it to check your own UI changes: open the dev server, take a screenshot, read console errors, click, type.
"""

from __future__ import annotations

import sys

from drover.daemon.daemon_client import call

HELP = {
    "open": "open an address (a port like 5173, localhost:5173/path or any http(s) URL) and wait for it to load",
    "reload": "reload the page and wait",
    "back": "go back", "forward": "go forward",
    "url": "print the address, title and whether it is loading",
    "screenshot": "save a PNG of the page (or of one element with --selector) and print its path",
    "console": "console errors and warnings since the page loaded",
    "network": "failed requests since the page loaded",
    "dom": "list what can be clicked or typed into (with selectors) and the page text; with a selector: its HTML",
    "click": "click the element a CSS selector matches",
    "type": "type text into the element a CSS selector matches (--enter presses Enter after)",
}


def add_browser_parser(sub) -> None:
    browser = sub.add_parser("browser", help="look at and drive the space's Browser page (desktop window): "
                                             "open | screenshot | console | network | dom | click | type ...")
    actions = browser.add_subparsers(dest="action", required=True, metavar="ACTION")
    for name, text in HELP.items():
        a = actions.add_parser(name, help=text, description=text)
        if name == "open":
            a.add_argument("url")
        if name in ("screenshot",):
            a.add_argument("--selector", "-s", help="only this element")
        if name == "dom":
            a.add_argument("selector", nargs="?", help="print this element's HTML instead of the outline")
        if name in ("click", "type"):
            a.add_argument("selector", help="CSS selector (see `dr browser dom`)")
        if name == "type":
            a.add_argument("text", help="the text ('-' reads it from stdin)")
            a.add_argument("--enter", action="store_true", help="press Enter after typing")
        a.add_argument("--space", help="another space than the one this pane is in")
        a.add_argument("--timeout", type=float, default=15, help="seconds to wait for the page (default 15)")


def cmd_browser(args) -> int:
    action_args = {"timeout": args.timeout}
    for key in ("url", "selector", "enter"):
        if getattr(args, key, None) not in (None, False):
            action_args[key] = getattr(args, key)
    if getattr(args, "text", None) is not None:
        action_args["text"] = sys.stdin.read().rstrip("\n") if args.text == "-" else args.text
    params = {"action": args.action, "args": action_args, "timeout": args.timeout + 15}
    if args.space:
        params["space"] = args.space
    result = call("browser.agent", params, timeout=args.timeout + 25)
    print((result or {}).get("text", "") if isinstance(result, dict) else result)
    return 0


COMMANDS = {"browser": cmd_browser}
