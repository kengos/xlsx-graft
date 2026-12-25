package io.github.kengos.xlsxgraft;

/**
 * The function a {@link Writer} calls to write the ops of one write session.
 *
 * <p>When {@code write} returns, also with a {@code return} from the middle of it, the workbook is
 * saved. When {@code write} throws, nothing is saved and the {@code Writer}'s method throws the
 * same exception instance, not wrapped. So a {@code write} that catches an exception and returns
 * saves the ops written before the exception.
 *
 * <p>{@code write} is called as a synchronous function, and the package cannot detect a {@code
 * write} that starts asynchronous work and returns without waiting for it ({@code session ->
 * fillAsync(session)}): the ops that work writes after {@code write} returned are not saved, the
 * {@link IllegalStateException} that a method of {@link WriteSession} throws to that work is not
 * thrown to the caller of the {@link Writer}'s method, and the result is a success. Asynchronous
 * work that only gets data is best finished before the {@code Writer}'s method is called.
 * Asynchronous work that uses the session must be waited for inside {@code write}, before it
 * returns ({@code session -> fillAsync(session).join()}). A test in which that work ends before
 * {@code write} returns passes even when {@code write} does not wait for it.
 *
 * @param <E> the checked exception {@code write} throws, which the {@code Writer}'s method throws
 *     too; a {@code write} that throws no checked exception needs no {@code try} or {@code throws}
 *     at the caller. A {@code write} that throws checked exceptions of two types uses {@code
 *     Exception}.
 */
@FunctionalInterface
public interface WriteBuild<E extends Exception> {

  /**
   * Writes the ops of the session.
   *
   * @param session the session, for use until this method returns
   * @throws E what the function throws, after which nothing is saved
   */
  void write(WriteSession session) throws E;
}
