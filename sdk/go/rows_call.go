package xlsxgraft

import "iter"

// rowsCall is one call of a row method that reads its rows. Each method takes
// the lock of the session, and none holds it while the rows are read, so the
// function that gives them may take as long as it likes, and use the session.
type rowsCall struct {
	handle *writeHandle
	// name is the call as an error names it, and number its number.
	name   string
	number int
	lines  *rowsLines
}

// rows is one call of the row method name, which writes rows as ops op.
func (h *writeHandle) rows(name, op, sheet string, rows iter.Seq2[WriteRow, error], options RowsOptions) error {
	c := &rowsCall{handle: h, name: name}
	if reads, err := c.begin(op, sheet, rows != nil, options); !reads {
		return err
	}
	returns := false
	defer func() {
		if !returns {
			c.left()
		}
	}()
	for row, failed := range rows {
		if reads, err := c.take(row, failed); !reads {
			returns = true
			return err
		}
	}
	err := c.end()
	returns = true
	return err
}

// begin looks at the arguments but the rows, and sends the ops held, so that no
// row is read when the engine refused one of them. As the methods after it, it
// reports whether to go on; when not, the row method returns the error.
func (c *rowsCall) begin(op, sheet string, given bool, options RowsOptions) (bool, error) {
	h := c.handle
	h.mu.Lock()
	defer h.mu.Unlock()
	number, takes, err := h.admit(c.name)
	if !takes {
		return false, err
	}
	c.number = number
	head, fault := rowsHead(op, sheet, options)
	if fault == nil && !given {
		fault = &jsonFault{why: "the rows are nil: give RowsOf[[]any]() for none"}
	}
	if fault != nil {
		return false, h.refuse(number, c.name, fault)
	}
	// The error is in the state.
	_ = h.flush()
	if takes, err := h.state.takes(); !takes {
		return false, err
	}
	c.lines = newRowsLines(head, h.process.lineLimit)
	h.state = h.state.reading()
	return true, nil
}

// take takes what the rows gave: a row, or the error they ended with.
func (c *rowsCall) take(row WriteRow, failed error) (bool, error) {
	h := c.handle
	h.mu.Lock()
	defer h.mu.Unlock()
	if reads, err := h.state.reads(); !reads {
		return false, err
	}
	if failed != nil {
		h.state = h.state.faulted(failed)
		return false, failed
	}
	line, fault := c.lines.add(row)
	if fault != nil {
		return false, h.refuse(c.number, c.name, fault)
	}
	if line == nil {
		return true, nil
	}
	return c.send(line)
}

// end sends the rows not sent yet, and opens the session to other ops again.
func (c *rowsCall) end() error {
	h := c.handle
	h.mu.Lock()
	defer h.mu.Unlock()
	if reads, err := h.state.reads(); !reads {
		return err
	}
	reads, err := c.send(c.lines.end())
	if reads {
		h.state = h.state.finished()
	}
	return err
}

// send sends line. The caller has the lock.
func (c *rowsCall) send(line *rowsLine) (bool, error) {
	c.handle.hold(line.json, lineOrigin{c.number, line.item})
	// The error is in the state.
	_ = c.handle.flush()
	return c.handle.state.reads()
}

// left is a panic, or runtime.Goexit, of the function that gives the rows.
func (c *rowsCall) left() {
	h := c.handle
	h.mu.Lock()
	defer h.mu.Unlock()
	h.state = h.state.interrupted("a panic or runtime.Goexit left it")
}
