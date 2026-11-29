// SPDX-License-Identifier: GPL-3.0-or-later
// Hosted regression against the installed Tesseract DLL, not copied kernels.
#include <tesseract/arch/intsimdmatrix.h>
#include <tesseract/arch/simddetect.h>
#include <tesseract/baseapi.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <ctime>
#include <iomanip>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>

#if !defined(_MSC_VER) || !defined(_M_ARM64) || defined(__clang__)
#error This witness requires the hosted native MSVC ARM64 compiler.
#endif
#if !defined(FAST_FLOAT)
#error The witness must use the packaged Tesseract FAST_FLOAT configuration.
#endif

namespace {
using namespace tesseract;
constexpr float kGuard = 12345.0F;

void Log(const char *level, const std::string &message) {
  const std::time_t now = std::time(nullptr);
  std::tm utc{};
  gmtime_s(&utc, &now);
  std::cerr << '[' << std::put_time(&utc, "%Y-%m-%d %H:%M:%S UTC") << "] ["
            << level << "] [TESSERACT-SIMD] " << message << '\n';
}

void Require(bool condition, const std::string &message) {
  if (!condition) {
    throw std::runtime_error(message);
  }
}

void Select(TessBaseAPI &api, const char *method) {
  Require(api.SetVariable("dotproduct", method), "Cannot select SIMD backend");
  SIMDDetect::Update();
  if (std::strcmp(method, "generic") == 0) {
    Require(IntSimdMatrix::intSimdMatrix == nullptr,
            "Generic dispatch retained an optimized matrix backend");
  } else {
    Require(IntSimdMatrix::intSimdMatrix == &IntSimdMatrix::intSimdMatrixNEON ||
                IntSimdMatrix::intSimdMatrix ==
                    &IntSimdMatrix::intSimdMatrixNEONDotProd,
            "Requested NEON dispatch was not selected");
  }
}

template <typename T>
void Exact(const std::vector<T> &expected, const std::vector<T> &actual,
           const char *name) {
  Require(expected.size() == actual.size() &&
              std::memcmp(expected.data(), actual.data(),
                          expected.size() * sizeof(T)) == 0,
          std::string(name) + " differs from the actual scalar DLL path or guard");
}

int VectorCases(TessBaseAPI &api) {
  std::vector<float> values = {
      0.0F, -0.0F, 1e-30F, -1e-30F, 0.5F / 256, 1.0F, -1.0F,
      15.99F, -15.99F, 4095.0F / 256, -4095.0F / 256, 16.0F, -16.0F,
      1e30F, -1e30F, 3e38F, -3e38F};
  for (int i = -4100; i <= 4100; i += 7) {
    const float value = i / 256.0F;
    values.insert(values.end(), {value, std::nextafter(value, 100.0F),
                                 std::nextafter(value, -100.0F)});
  }
  for (int i = -260; i <= 260; ++i) {
    const float value = i / 254.0F;
    values.insert(values.end(), {value, std::nextafter(value, 100.0F),
                                 std::nextafter(value, -100.0F)});
  }
  const std::array<int, 12> lengths = {
      0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, static_cast<int>(values.size())};
  for (const int n : lengths) {
    Select(api, "generic");
    const auto generic_tanh = TanhVector;
    const auto generic_logistic = LogisticVector;
    const auto generic_int8 = FloatToInt8Vector;
    std::vector<float> tanh(n + 2, kGuard), logistic(n + 2, kGuard);
    std::vector<int8_t> quantized(n + 2, 99);
    TanhVector(n, values.data(), tanh.data() + 1);
    LogisticVector(n, values.data(), logistic.data() + 1);
    FloatToInt8Vector(n, values.data(), quantized.data() + 1);
    Select(api, "neon");
    Require(TanhVector != generic_tanh && LogisticVector != generic_logistic &&
                FloatToInt8Vector != generic_int8,
            "NEON activation/quantization dispatch fell back to scalar functions");
    std::vector<float> actual_tanh(n + 2, kGuard), actual_logistic(n + 2, kGuard);
    std::vector<int8_t> actual_int8(n + 2, 99);
    TanhVector(n, values.data(), actual_tanh.data() + 1);
    LogisticVector(n, values.data(), actual_logistic.data() + 1);
    FloatToInt8Vector(n, values.data(), actual_int8.data() + 1);
    Exact(tanh, actual_tanh, "TanhVector");
    Exact(logistic, actual_logistic, "LogisticVector");
    Exact(quantized, actual_int8, "FloatToInt8Vector");
    std::vector<float> in_place(n + 2, kGuard);
    std::copy_n(values.begin(), n, in_place.begin() + 1);
    TanhVector(n, in_place.data() + 1, in_place.data() + 1);
    Exact(tanh, in_place, "In-place TanhVector");
    std::copy_n(values.begin(), n, in_place.begin() + 1);
    LogisticVector(n, in_place.data() + 1, in_place.data() + 1);
    Exact(logistic, in_place, "In-place LogisticVector");
  }
  return static_cast<int>(lengths.size());
}

int Weight(int row, int column) { return (row * 13 + column * 7) % 11 - 5; }
int Bias(int row) { return row % 7 - 3; }

int MatrixCases(const IntSimdMatrix &kernel) {
  Require(kernel.num_outputs_per_register_ == 8 &&
              kernel.max_output_registers_ == 1 &&
              kernel.num_inputs_per_register_ == 16 &&
              kernel.num_inputs_per_group_ == 16 &&
              kernel.matrixDotVectorFunction != nullptr,
          "Pinned NEON matrix layout changed; review the witness packing");
  int cases = 0;
  for (const int inputs : {1, 15, 16, 17, 31, 32}) {
    for (const int outputs : {1, 7, 8, 9, 15, 16, 17}) {
      const int padded_inputs = (inputs + 15) / 16 * 16;
      const int padded_outputs = (outputs + 7) / 8 * 8;
      std::vector<int8_t> input(padded_inputs, 0), shaped;
      for (int column = 0; column < inputs; ++column) {
        input[column] = static_cast<int8_t>((column * 3) % 9 - 4);
      }
      for (int group = 0; group < padded_outputs; group += 8) {
        for (int block = 0; block < padded_inputs; block += 16) {
          for (int row = group; row < group + 8; ++row) {
            for (int column = block; column < block + 16; ++column) {
              shaped.push_back(static_cast<int8_t>(
                  row < outputs && column < inputs ? Weight(row, column) : 0));
            }
          }
        }
        for (int row = group; row < group + 8; ++row) {
          shaped.push_back(static_cast<int8_t>(row < outputs ? Bias(row) : 0));
        }
      }
      Require(shaped.size() ==
                  static_cast<size_t>((padded_inputs + 1) * padded_outputs),
              "Invalid witness matrix packing");
      std::vector<float> scales(outputs), expected(outputs + 2, kGuard);
      std::vector<float> actual(outputs + 2, kGuard);
      for (int row = 0; row < outputs; ++row) {
        scales[row] = (row % 3 + 1) * 0.125F;
        int total = Bias(row) * 127;
        for (int column = 0; column < inputs; ++column) {
          total += Weight(row, column) * input[column];
        }
        expected[row + 1] = total * scales[row];
      }
      kernel.matrixDotVectorFunction(outputs, inputs + 1, shaped.data(),
                                     scales.data(), input.data(), actual.data() + 1);
      Exact(expected, actual, "NEON matrix including signed bias and output tails");
      ++cases;
    }
  }
  return cases;
}
} // namespace

int main() {
  try {
    Log("INFO", "Comparing actual Tesseract DLL scalar and NEON kernels");
    Log("WARNING", "CPU kernel admission does not qualify GPU or corpus accuracy");
    Require(std::string(tesseract::TessBaseAPI::Version()) == "5.5.5",
            "Loaded Tesseract version differs from the reviewed source");
    Require(tesseract::SIMDDetect::IsNEONAvailable(), "Native ARM64 lacks NEON dispatch");
    tesseract::TessBaseAPI api;
    const int vectors = VectorCases(api);
    const bool sdot = tesseract::SIMDDetect::IsNEONDotProdAvailable();
    int matrices = MatrixCases(tesseract::IntSimdMatrix::intSimdMatrixNEON);
    Require(tesseract::IntSimdMatrix::intSimdMatrixNEONDotProd.matrixDotVectorFunction !=
                nullptr,
            "Optional NEON dot-product matrix definition is absent");
    if (sdot) {
      matrices += MatrixCases(tesseract::IntSimdMatrix::intSimdMatrixNEONDotProd);
    }
    Log("DEBUG", "Validated vector/tail guards, in-place calls and signed matrix biases");
    std::cout << "{\"schema\":1,\"passed\":true,\"failed\":0,\"skipped\":0,"
              << "\"library_version\":\"5.5.5\",\"compiler\":\"msvc-arm64\","
              << "\"compiler_version\":" << _MSC_FULL_VER << ','
              << "\"neon_selected\":true,\"scalar_vector_exact\":true,"
              << "\"output_guards\":true,\"in_place\":true,"
              << "\"vector_cases\":" << vectors << ",\"matrix_cases\":" << matrices
              << ",\"tests\":" << vectors + matrices
              << ",\"sdot_exercised\":" << (sdot ? "true" : "false") << "}\n";
    Log("INFO", "Actual DLL NEON numerical admission passed");
    return 0;
  } catch (const std::exception &error) {
    Log("ERROR", error.what());
    return 1;
  }
}
