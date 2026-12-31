// The write functions of the real engine library behind a Proxy of XlsxGraftLibrary that records
// what the SDK calls, so a test reads the NDJSON the SDK sent and counts the handle's finish and
// close. A test can also run code before a function or after the function returned (to throw, or to
// start a thread) and can make a function return a status no workbook makes the engine return.

package io.github.kengos.xlsxgraft;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class WriteSpy implements InvocationHandler {

  static final Library LIBRARY =
      Library.open(Repo.ENGINE_LIBRARY, Collections.<String, String>emptyMap());

  /** The name of each function called, without its {@code xlsx_graft_write_} prefix. */
  final List<String> calls = new ArrayList<>();

  /** Each chunk given to {@code send}, decoded as UTF-8. */
  final List<String> chunks = new ArrayList<>();

  /** Code to run before the function of the name. */
  final Map<String, Runnable> before = new HashMap<>();

  /** Code to run after the engine's function of the name returned. */
  final Map<String, Runnable> after = new HashMap<>();

  /**
   * The status the function of the name returns. {@code path} and {@code bytes} are then not
   * called, so no handle is made; every other function is called and its status replaced.
   */
  final Map<String, Integer> statuses = new HashMap<>();

  /** The NDJSON lines given to {@code send}, in the order sent. */
  List<String> lines() {
    return Arrays.asList(String.join("", chunks).split("\n"));
  }

  XlsxGraftLibrary api() {
    return (XlsxGraftLibrary)
        Proxy.newProxyInstance(
            XlsxGraftLibrary.class.getClassLoader(), new Class<?>[] {XlsxGraftLibrary.class}, this);
  }

  WriteCall call() {
    return new WriteCall(
        api(),
        LIBRARY.function("xlsx_graft_error_message"),
        LIBRARY.function("xlsx_graft_error_detail"));
  }

  /** A writer of the default policy whose write functions this spy records. */
  Writer writer() {
    return writer(null);
  }

  /** As {@link #writer()}, under {@code policy}. */
  Writer writer(Map<String, ?> policy) {
    return new Writer(policy, new VerifyCall(LIBRARY), call());
  }

  @Override
  public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
    String name = method.getName().replace("xlsx_graft_write_", "");
    calls.add(name);
    if (name.equals("send")) {
      chunks.add(new String((byte[]) args[1], StandardCharsets.UTF_8));
    }
    Runnable hook = before.get(name);
    if (hook != null) {
      hook.run();
    }
    Integer status = statuses.get(name);
    if (status != null && (name.equals("path") || name.equals("bytes"))) {
      return status;
    }
    Object answer;
    try {
      answer = method.invoke(LIBRARY.api(), args);
    } catch (InvocationTargetException thrown) {
      throw thrown.getCause();
    }
    Runnable done = after.get(name);
    if (done != null) {
      done.run();
    }
    return status != null ? status : answer;
  }
}
