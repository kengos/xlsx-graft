// The position of a value in an argument, as an exception message writes the position. The path is
// built only when a message is written, so reading rows and cells builds no string.

package io.github.kengos.xlsxgraft;

final class Place {

  // The position of the map or list that holds the value; null for an argument itself.
  private final Place parent;
  // The argument's name or the key; null for an element of a list.
  private final String name;
  private final int index;
  // Which op the argument is of, such as "cell A1 of the sheet Data"; null when the caller of
  // Place.of gave none.
  private final String context;
  private final int depth;

  private Place(Place parent, String name, int index, String context) {
    this.parent = parent;
    this.name = name;
    this.index = index;
    this.context = context;
    this.depth = parent == null ? 0 : parent.depth + 1;
  }

  /** The position of the argument {@code name}. */
  static Place of(String name) {
    return new Place(null, name, 0, null);
  }

  /**
   * The position of the argument {@code name}; {@code context} says which op the argument is of.
   */
  static Place of(String name, String context) {
    return new Place(null, name, 0, context);
  }

  /** The position of the element {@code index} of the list at this position. */
  Place element(int index) {
    return new Place(this, null, index, context);
  }

  /** The position of the value under {@code key} of the map at this position. */
  Place key(String key) {
    return new Place(this, key, 0, context);
  }

  /**
   * The number of maps and lists the value is inside, the argument included; 0 for the argument
   * itself.
   */
  int depth() {
    return depth;
  }

  /**
   * The position as it starts an exception message: the path between backquotes, then context, each
   * {@link Quoted} on its own.
   */
  String subject() {
    String path = "`" + this + "`";
    return context == null ? path : path + " (" + Quoted.of(context) + ")";
  }

  /** The path, such as {@code rows[3].height}, {@link Quoted} for a message. */
  @Override
  public String toString() {
    return Quoted.of(path());
  }

  // The path with the keys as the caller gave them.
  private String path() {
    if (parent == null) {
      return name;
    }
    return name == null ? parent.path() + "[" + index + "]" : parent.path() + "." + name;
  }
}
