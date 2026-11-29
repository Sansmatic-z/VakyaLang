"""Frozen Python-hosted legacy backend for Vak bootstrap migration.

This module intentionally exposes a small stable API that Vak-written
bootstrap stages can call through the Python bridge while the native
compiler core is still being built.
"""

from __future__ import annotations

import hashlib
from pathlib import Path
from typing import Any

from runtime.src.bytecode import Bytecode
from runtime.src.bytecode import NO_DEFAULT
from runtime.src.interpreter import VakInterpreter
from runtime.src.opcodes import OpCode


_OPCODE_16BIT_NAMES = {
    "LOAD_CONST",
    "CALL_BUILTIN",
    "JUMP",
    "JUMP_IF_TRUE",
    "JUMP_IF_FALSE",
    "IMPORT_NAME",
    "SETUP_EXCEPT",
    "FOR_ITER",
    "ATTR_GET",
    "ATTR_SET",
}


def _sha256(path: str | Path) -> str:
    path = Path(path)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _artifact_report(source_path: str | Path, output_path: str | Path, bytecode: Bytecode) -> dict[str, Any]:
    output_path = Path(output_path)
    meta_path = Bytecode.companion_path(output_path)
    return {
        "source_path": str(Path(source_path).resolve()),
        "compiled_path": str(output_path.resolve()),
        "meta_path": str(meta_path.resolve()),
        "byte_hash": _sha256(output_path),
        "meta_hash": _sha256(meta_path),
        "code_bytes": len(bytecode.code),
        "constants": len(bytecode.constants),
    }


def _decode_spec_value(value: Any) -> Any:
    if isinstance(value, dict):
        if value.get("__vak_default__") == "no_default":
            return NO_DEFAULT
        return {
            key: _decode_spec_value(item)
            for key, item in value.items()
        }
    if isinstance(value, list):
        return [_decode_spec_value(item) for item in value]
    if isinstance(value, tuple):
        return tuple(_decode_spec_value(item) for item in value)
    return value


def compile_file_to_artifact(source_path: str | Path, output_path: str | Path) -> dict[str, Any]:
    source_path = Path(source_path).resolve()
    output_path = Path(output_path).resolve()
    output_path.parent.mkdir(parents=True, exist_ok=True)

    interpreter = VakInterpreter()
    source = source_path.read_text(encoding="utf-8")
    bytecode = interpreter.compile_only(source, filename=str(source_path))

    output_path.write_bytes(bytecode.to_bytes())
    Bytecode.companion_path(output_path).write_text(
        bytecode.to_abi_json(),
        encoding="utf-8",
        newline="",
    )
    return _artifact_report(source_path, output_path, bytecode)


def reproduce_file_to_artifacts(
    source_path: str | Path,
    output_a: str | Path,
    output_b: str | Path,
) -> dict[str, Any]:
    first = compile_file_to_artifact(source_path, output_a)
    second = compile_file_to_artifact(source_path, output_b)
    return {
        "पहला": first,
        "दूसरा": second,
        "same_byte_hash": first["byte_hash"] == second["byte_hash"],
        "same_meta_hash": first["meta_hash"] == second["meta_hash"],
    }


def _apply_spec(bytecode: Bytecode, spec: dict[str, Any]) -> Bytecode:
    bytecode.constants = list(_decode_spec_value(spec.get("constants", [])))
    bytecode.var_names = list(spec.get("var_names", []))
    bytecode.param_names = list(spec.get("param_names", []))
    bytecode.defaults = list(_decode_spec_value(spec.get("defaults", [])))
    bytecode.varargs_name = spec.get("varargs_name")
    bytecode.num_params = int(spec.get("num_params", 0))
    bytecode.source_path = spec.get("source_path")
    bytecode.global_names = set(spec.get("global_names", []))
    bytecode.nonlocal_names = set(spec.get("nonlocal_names", []))
    bytecode.local_names = set(spec.get("local_names", []))
    bytecode.closure_names = set(spec.get("closure_names", []))
    bytecode.type_hints = dict(spec.get("type_hints", {}))
    bytecode.is_async = bool(spec.get("is_async", False))
    # B6: native emitter carries the ABI-shaped VibhaktiSignature dict —
    # decode it so the artifact encoder round-trips it exactly
    bytecode.vibhakti_signature = Bytecode._decode_vibhakti_signature(
        spec.get("vibhakti_signature")
    )

    for function_name, function_spec in (spec.get("functions") or {}).items():
        nested = Bytecode(function_spec.get("name", function_name))
        bytecode.functions[function_name] = _apply_spec(nested, function_spec)

    for instruction in spec.get("instructions", []):
        op_name = instruction["op"]
        opcode = OpCode[op_name]
        width = int(instruction.get("width", 16 if op_name in _OPCODE_16BIT_NAMES else 0))
        operand = instruction.get("operand")
        operands = list(instruction.get("operands", []))

        if width == 16:
            if operand is None:
                raise ValueError(f"{op_name} requires 'operand' for width=16")
            bytecode.emit_16bit(opcode, int(operand))
            continue

        if operand is not None and not operands:
            operands = [operand]

        bytecode.emit(opcode, *[int(value) for value in operands])

    return bytecode


def assemble_spec_to_artifact(spec: dict[str, Any], output_path: str | Path) -> dict[str, Any]:
    output_path = Path(output_path).resolve()
    output_path.parent.mkdir(parents=True, exist_ok=True)

    bytecode = _apply_spec(Bytecode(spec.get("name", "<module>")), spec)

    output_path.write_bytes(bytecode.to_bytes())
    Bytecode.companion_path(output_path).write_text(
        bytecode.to_abi_json(),
        encoding="utf-8",
        newline="",
    )
    source_path = spec.get("source_path") or "<assembly>"
    return _artifact_report(source_path, output_path, bytecode)


def verify_nyaya_proof_payload(
    statement: str,
    evidence_specs: list[Any],
    statement_spec: Any,
    kernel_spec: Any,
    certificate_hint: str | None,
) -> dict[str, Any]:
    """B5: bridge for the native सिद्धि (ProofDeclaration) emitter.

    The Vak-written compiler cannot build reference AST objects directly, so
    it sends rewrite-node specs (the same ABI shape encode_rewrite_node
    produces) plus tagged evidence statements; this side rebuilds the exact
    reference nodes and runs the real NyayaProofVerifier. Returns a
    JSON-safe report whose payload is byte-identical to what the reference
    compiler embeds for the same proof.
    """
    from runtime.src.ast_nodes import (
        AssignExpr,
        Block,
        ExprStmt,
        PrintStmt,
        ReturnStmt,
        VarDecl,
    )
    from runtime.src.nyaya_verifier import NyayaProofVerifier
    from runtime.src.rewrite_engine import decode_rewrite_node

    evidence_stmts: list[Any] = []
    for item in evidence_specs:
        kind = item.get("stmt")
        if kind == "expr":
            evidence_stmts.append(
                ExprStmt(expr=decode_rewrite_node(item["expr"]), line=0)
            )
        elif kind == "assign":
            evidence_stmts.append(
                ExprStmt(
                    expr=AssignExpr(
                        target=decode_rewrite_node(item["target"]),
                        op="=",
                        value=decode_rewrite_node(item["value"]),
                        line=0,
                    ),
                    line=0,
                )
            )
        elif kind == "print":
            evidence_stmts.append(
                PrintStmt(
                    values=[decode_rewrite_node(v) for v in item["values"]],
                    line=0,
                )
            )
        elif kind == "var":
            evidence_stmts.append(
                VarDecl(
                    names=list(item["names"]),
                    value=decode_rewrite_node(item["value"]),
                    line=0,
                )
            )
        elif kind == "return":
            evidence_stmts.append(
                ReturnStmt(value=decode_rewrite_node(item["value"]), line=0)
            )
        else:
            raise ValueError(f"unsupported evidence statement kind: {kind}")

    evidence = Block(stmts=evidence_stmts, line=0)
    statement_expr = (
        decode_rewrite_node(statement_spec) if statement_spec is not None else None
    )
    kernel_expr = (
        decode_rewrite_node(kernel_spec) if kernel_spec is not None else None
    )

    verifier = NyayaProofVerifier()
    certificate = verifier.verify_proof(
        statement,
        evidence,
        statement_expr=statement_expr,
        kernel_expr=kernel_expr,
        certificate_hint=certificate_hint,
    )
    return {
        "verified": bool(certificate.verified),
        "reason": certificate.reason,
        "payload": certificate.payload,
    }
