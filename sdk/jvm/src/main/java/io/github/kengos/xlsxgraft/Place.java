// The position of a value in an argument, as an exception message writes the position.

package io.github.kengos.xlsxgraft;

final class Place {

  private final String path;

  private Place(String path) {
    this.path = path;
  }

  /** The position of the argument {@code name}. */
  static Place of(String name) {
    return new Place(name);
  }

  /** The position as it starts an exception message: the path between backquotes. */
  String subject() {
    return "`" + path + "`";
  }

  /** The path, such as {@code height}. */
  @Override
  public String toString() {
    return path;
  }
}
