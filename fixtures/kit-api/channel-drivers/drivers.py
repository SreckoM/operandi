"""Small channel modifiers. All values are exchanged in declared port order.

Sum and Total share `add`: it adds however many inputs arrive."""


def number(value):
    return {"type": "number", "value": value}


def split(arguments, bulk):
    assert not bulk
    source = arguments["inputs"][0]["value"]
    return [number(source), number(2 * source)], b""


def add(arguments, bulk):
    assert not bulk
    return [number(sum(port["value"] for port in arguments["inputs"]))], b""
