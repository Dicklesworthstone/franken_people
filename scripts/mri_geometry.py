"""Local calipers on one conventional MR series. No imaging data in the model.

Array indices are (slice, row, column). DICOM patient coordinates use
millimetres, +X left, +Y posterior and +Z superior for a biped. Origin and
identifiers are deliberately absent from the output. See docs/mri.md.
"""
from dataclasses import dataclass
from math import isfinite
import warnings

import numpy as np
from pydicom import dcmread


class InvalidSeries(ValueError):
    """Static failure reasons only. Do not propagate source metadata."""


# Only the loader sees instance identities, for grouping and duplicate checks.
TAGS = [
    "Modality", "SeriesInstanceUID", "SOPInstanceUID", "FrameOfReferenceUID",
    "AnatomicalOrientationType", "ImageOrientationPatient", "ImagePositionPatient",
    "PixelSpacing", "Rows", "Columns", "NumberOfFrames", "SamplesPerPixel",
    "PhotometricInterpretation", "BitsAllocated", "BitsStored", "HighBit",
    "PixelRepresentation", "PixelData", "BurnedInAnnotation",
]


def read_slice(stream):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            return dcmread(stream, specific_tags=TAGS)
        except Exception:
            raise InvalidSeries("Cannot decode a DICOM slice") from None


def vector(ds, name, count):
    try:
        value = np.asarray(ds.get(name), dtype=float)
    except (ValueError, TypeError):
        raise InvalidSeries("Malformed spatial attribute") from None
    if value.shape != (count,) or not np.isfinite(value).all():
        raise InvalidSeries("Missing or nonfinite " + name)
    return value


@dataclass(frozen=True, repr=False, eq=False)
class Grid:
    order: tuple
    shape: tuple
    spacing_mm: tuple
    # Centred coordinates, with no patient origin.
    offsets_mm: np.ndarray
    row_mm: np.ndarray
    column_mm: np.ndarray

    def point_mm(self, index):
        k, r, c = index
        if not isinstance(k, (int, np.integer)) or not all(
                isfinite(x) and 0 <= x < n for x, n in zip(index, self.shape, strict=True)):
            raise ValueError("Point outside measured volume")
        return self.offsets_mm[k] + r*self.row_mm + c*self.column_mm

    def distance_mm(self, a, b):
        return float(np.linalg.norm(self.point_mm(a) - self.point_mm(b)))

    def pixels(self, datasets):
        """Return only decoded scalar values, ordered by projected position."""
        current = geometry(datasets)
        if (current.shape != self.shape or current.order != self.order
                or not np.array_equal(current.offsets_mm, self.offsets_mm)
                or not np.array_equal(current.row_mm, self.row_mm)
                or not np.array_equal(current.column_mm, self.column_mm)):
            raise InvalidSeries("Slice order or geometry changed")
        volume = np.empty(self.shape, dtype=np.float32)
        for k, i in enumerate(self.order):
            try:
                plane = datasets[i].pixel_array
            except Exception:
                raise InvalidSeries("Pixel data unavailable") from None
            if plane.shape != self.shape[1:]:
                raise InvalidSeries("Unexpected pixel dimensions")
            volume[k] = plane
        return volume


def geometry(datasets):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            return _geometry(datasets)
        except InvalidSeries:
            raise
        except (OverflowError, ValueError, TypeError, AttributeError):
            raise InvalidSeries("Malformed DICOM attributes") from None


def _geometry(datasets):
    if not 2 <= len(datasets) <= 4096:
        raise InvalidSeries("Expected one multi-slice series")
    first = datasets[0]
    ids = set()
    points = []
    direction = vector(first, "ImageOrientationPatient", 6).reshape(2, 3)
    spacing = vector(first, "PixelSpacing", 2)
    if np.any(spacing <= 0) or not np.allclose(direction @ direction.T, np.eye(2),
                                               rtol=0, atol=1e-5):
        raise InvalidSeries("Invalid spacing or direction cosines")
    rows, cols = int(first.get("Rows", 0)), int(first.get("Columns", 0))
    if min(rows, cols) < 2 or rows*cols*len(datasets) > 320_000_000:
        raise InvalidSeries("Unsupported volume size")
    for ds in datasets:
        if ds.get("Modality") != "MR" or ds.get("AnatomicalOrientationType","BIPED") != "BIPED":
            raise InvalidSeries("Expected biped MR")
        if ds.get("BurnedInAnnotation", "NO") != "NO":
            raise InvalidSeries("Burned-in annotations are unsupported")
        if (int(ds.get("NumberOfFrames",1)) != 1 or ds.get("SamplesPerPixel") != 1
                or ds.get("PhotometricInterpretation") != "MONOCHROME2"
                or ds.get("BitsAllocated") not in (8,16)):
            raise InvalidSeries("Expected conventional single-frame grayscale images")
        for key in ("FrameOfReferenceUID", "SeriesInstanceUID"):
            if not ds.get(key) or ds.get(key) != first.get(key):
                raise InvalidSeries("Mixed or unidentified coordinate frames or series")
        instance = ds.get("SOPInstanceUID")
        if not instance or instance in ids:
            raise InvalidSeries("Repeated or unidentified instance")
        ids.add(instance)
        if (ds.get("Rows") != rows or ds.get("Columns") != cols
                or not np.allclose(vector(ds,"PixelSpacing",2), spacing, atol=1e-6, rtol=0)
                or not np.allclose(vector(ds,"ImageOrientationPatient",6), direction.ravel(),
                                   atol=1e-5, rtol=0)):
            raise InvalidSeries("Inconsistent in-plane geometry")
        points.append(vector(ds,"ImagePositionPatient",3))
    # IOP's first triplet follows increasing column index. PixelSpacing's
    # first entry is instead the step between consecutive rows.
    along_col, along_row = direction
    normal = np.cross(along_col, along_row)
    normal /= np.linalg.norm(normal)
    locations = np.asarray(points) @ normal
    order = np.argsort(locations)
    steps = np.diff(locations[order])
    step = float(np.median(steps))
    if not np.isfinite(steps).all() or min(steps) <= 0 or np.max(abs(steps-step)) > 0.001:
        raise InvalidSeries("Duplicate, missing or irregularly spaced planes")
    offsets = np.asarray(points)[order] - points[order[0]]
    if np.max(abs(offsets @ direction.T)) > 0.001:
        raise InvalidSeries("Sheared or translated planes")
    return Grid(tuple(map(int, order)), (len(order), rows, cols),
                (step, float(spacing[0]), float(spacing[1])), offsets,
                along_row*spacing[0], along_col*spacing[1])
