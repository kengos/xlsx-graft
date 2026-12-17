//! Unit tests for the chunks the session's thread reads: when the caller is
//! signalled, the end of the ops, and a sender that was dropped.

use super::{Chunks, Piece};
use std::io::{BufRead, Read};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

/// Chunks, the sender that feeds them and the receiver of their signals.
fn chunks() -> (Chunks, SyncSender<Piece>, Receiver<()>) {
    let (pieces, from_caller) = sync_channel(1);
    let (to_caller, taken) = sync_channel(1);
    (Chunks::new(from_caller, to_caller), pieces, taken)
}

#[test]
fn the_caller_is_signalled_once_a_chunk_is_read_to_its_end_and_not_before_the_first() {
    let (mut chunks, pieces, taken) = chunks();
    pieces.send(Piece::Chunk(b"ab".to_vec())).unwrap();
    assert_eq!(chunks.fill_buf().unwrap(), b"ab");
    assert_eq!(taken.try_recv(), Err(TryRecvError::Empty));
    chunks.consume(1);
    assert_eq!(chunks.fill_buf().unwrap(), b"b");
    assert_eq!(taken.try_recv(), Err(TryRecvError::Empty));
    chunks.consume(1);
    pieces.send(Piece::Chunk(b"cd".to_vec())).unwrap();
    assert_eq!(chunks.fill_buf().unwrap(), b"cd");
    assert_eq!(taken.try_recv(), Ok(()));
    assert_eq!(taken.try_recv(), Err(TryRecvError::Empty));
    chunks.consume(2);
    pieces.send(Piece::End).unwrap();
    assert_eq!(chunks.fill_buf().unwrap(), b"");
    assert_eq!(taken.try_recv(), Ok(()));
}

#[test]
fn the_end_of_the_ops_is_the_end_of_the_input_every_time_it_is_read() {
    let (mut chunks, pieces, taken) = chunks();
    pieces.send(Piece::Chunk(b"xyz".to_vec())).unwrap();
    let mut buffer = [0_u8; 2];
    assert_eq!(chunks.read(&mut buffer).unwrap(), 2);
    assert_eq!(&buffer, b"xy");
    assert_eq!(chunks.read(&mut buffer).unwrap(), 1);
    assert_eq!(buffer[0], b'z');
    pieces.send(Piece::End).unwrap();
    assert_eq!(chunks.read(&mut buffer).unwrap(), 0);
    assert_eq!(chunks.read(&mut buffer).unwrap(), 0);
    assert_eq!(taken.try_recv(), Ok(()));
    assert_eq!(taken.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn a_sender_that_was_dropped_is_an_io_error() {
    let (mut chunks, pieces, _taken) = chunks();
    drop(pieces);
    let error = chunks.fill_buf().unwrap_err();
    // The result that holds this message is dropped with the feed; the text is
    // compared only so that a change to it is seen in review.
    assert_eq!(error.to_string(), "the ops were closed before they ended");
}

#[test]
fn a_chunk_read_to_its_end_is_freed_before_the_next_piece_is_received() {
    let (mut chunks, pieces, _taken) = chunks();
    pieces.send(Piece::Chunk(b"ab".to_vec())).unwrap();
    assert_eq!(chunks.fill_buf().unwrap(), b"ab");
    chunks.consume(2);
    drop(pieces);
    assert!(chunks.fill_buf().is_err());
    assert_eq!(chunks.chunk.capacity(), 0);
}

#[test]
fn consuming_more_than_is_left_stops_at_the_end_of_the_chunk() {
    let (mut chunks, pieces, _taken) = chunks();
    pieces.send(Piece::Chunk(b"ab".to_vec())).unwrap();
    assert_eq!(chunks.fill_buf().unwrap(), b"ab");
    chunks.consume(9);
    pieces.send(Piece::End).unwrap();
    assert_eq!(chunks.fill_buf().unwrap(), b"");
}
