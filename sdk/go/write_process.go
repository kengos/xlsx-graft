package xlsxgraft

import (
	"bytes"
	"context"
	"io"
	"os/exec"
	"strings"
)

// blankBytes is how much white space follows the lines of a send, line feeds
// included: more than a pipe (64 KiB, on Linux with pages of 4 KiB) and the
// engine's read buffer (8 KiB) hold together.
const blankBytes = 72*1024 + 2

// writeProcess is `xlsx-graft write` started, its ops written to its stdin
// (docs/sdk.md § Writing (`write`)).
//
// A write to a pipe succeeds before the CLI has read it, so [writeProcess.send]
// writes blank lines after the ops, which the engine skips and counts: that
// write ends once the engine has read past the ops, and fails when the engine
// stopped at one of them and the CLI ended.
type writeProcess struct {
	ctx            context.Context
	cmd            *exec.Cmd
	stdin          io.WriteCloser
	stdout, stderr bytes.Buffer
	// blank are the lines of white space, blankLines of them.
	blank      []byte
	blankLines int
	// lineLimit is the longest line this package makes of rows that go in
	// more than one.
	lineLimit int
	// unhook stops ctx closing stdin.
	unhook func() bool
	waited bool
}

// startWrite starts the CLI with args, as [runCLI] runs it but for its stdin.
// lineLimit is the longest line the engine takes, blank ones too. Its errors
// are runCLI's.
func startWrite(ctx context.Context, cli string, args []string, lineLimit int) (*writeProcess, error) {
	p := &writeProcess{ctx: ctx, cmd: cliCommand(ctx, cli, args), lineLimit: lineLimit}
	p.blank, p.blankLines = blankOf(lineLimit)
	p.cmd.Stdout = &p.stdout
	p.cmd.Stderr = &p.stderr
	// StdinPipe fails only as Start would (no pipe to be had), so the two are
	// reported alike.
	stdin, err := p.cmd.StdinPipe()
	if err == nil {
		err = p.cmd.Start()
	}
	if err := started(ctx, cli, err); err != nil {
		return nil, err
	}
	p.stdin = stdin
	// The CLI killed, a write waits on stdin until every process that holds
	// it ends, as one started through a script may not: closing it ends the
	// write at once.
	p.unhook = context.AfterFunc(ctx, func() { _ = stdin.Close() })
	return p, nil
}

// blankOf is [blankBytes] of white space in lines of lineLimit spaces and a
// last one of what is left, and how many lines those are.
func blankOf(lineLimit int) ([]byte, int) {
	full, rest := blankBytes/(lineLimit+1), blankBytes%(lineLimit+1)
	blank := strings.Repeat(strings.Repeat(" ", lineLimit)+"\n", full)
	if rest == 0 {
		return []byte(blank), full
	}
	return []byte(blank + strings.Repeat(" ", rest-1) + "\n"), full + 1
}

// send writes lines, each with its line feed, and the blank lines, and reports
// whether the engine read the lines. When ctx ended the send, the error is
// ctx's. Any other failure is the CLI reading no more, whatever the error of
// the write: its result says why.
func (p *writeProcess) send(lines []byte) (bool, error) {
	for _, data := range [][]byte{lines, p.blank} {
		if _, err := p.stdin.Write(data); err != nil {
			return false, p.ctx.Err()
		}
	}
	return true, nil
}

// last writes line, the last one, given without its line feed, and no blank
// line after it. Whether the CLI read it is told by how it ends.
func (p *writeProcess) last(line []byte) {
	_, _ = p.stdin.Write(append(bytes.Clone(line), '\n'))
}

// wait closes stdin, which is the end of the ops, and waits for the CLI to
// end. The error is ctx's when ctx is done and the CLI did not end well. A
// second call does nothing.
func (p *writeProcess) wait() (run, error) {
	if p.waited {
		return run{}, nil
	}
	p.waited = true
	_ = p.stdin.Close()
	err := p.cmd.Wait()
	p.unhook()
	if done := canceled(p.ctx, p.cmd.ProcessState); done != nil {
		return run{}, done
	}
	return ended(p.cmd.ProcessState, err, p.stdout.String(), p.stderr.String()), nil
}
