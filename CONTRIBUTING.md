# Contributing

Zehin is an alpha. The most useful thing you can send now is a note that looks wrong or behaves badly.

## Report a problem

[Open an issue](https://github.com/hajizadaravan/zehin/issues/new/choose) and add the smallest note that shows it. Make one up instead of sending your own: everybody can read issues.

If Zehin lost something you wrote, say so in the title. Those come before everything else. Before you try again, copy the notes folder and `~/.local/state/zehin`, where unsaved text and earlier versions are kept. Do not attach that copy, your notes are in it.

A security problem goes [another way](SECURITY.md).

## Suggest something

Look at the [roadmap](docs/roadmap.md) first. It gives the order of the big parts and a short list of what Zehin will not do. If your idea is not there, open an issue and describe what you were trying to get done.

## Change the code

For a small fix, send a pull request. For anything you would need to explain, open an issue first, so that your work is not lost if the answer is no.

[AGENTS.md](AGENTS.md) holds the rules for people and for coding agents: what is settled, what must never break, the speed limits, how to build and which checks to run. [Architecture](docs/architecture.md) shows where things are.

A pull request is ready when:

- it does one thing;
- the tests and checks from AGENTS.md pass;
- a fix comes with a test that fails without it;
- a change you can see comes with a picture from before and after, by day and by night;
- the commit message looks like `fix(editor): keep the cursor in place after a paste`, as in [Conventional Commits](https://www.conventionalcommits.org).

You can use a coding agent. Read and run what it wrote before you send it, because the questions will come to you.

## Translate

Copy `i18n/zehin_az.ts`, change `language` at the top to yours, and translate it in Qt Linguist or a text editor. Send the file as it is. Adding the language to the settings is my part.

Mistakes in the Azerbaijani text are worth reporting too.

## License

What you send is published under the [Mozilla Public License 2.0](LICENSE), like the rest of Zehin. Do not send code copied from another notes app, whatever its license.
