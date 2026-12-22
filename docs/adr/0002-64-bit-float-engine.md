# 64-bit float throughout the sound engine

The engine computes audio in 64-bit float from the voices to the master output, and converts to a lower precision only when handing audio to macOS or writing a WAV file. This is deliberate even though the output is 32-bit or lower and the difference from a good 32-bit engine is probably inaudible: low-frequency filters stay cleaner, rounding errors accumulate less, and the extra CPU cost should be small with 8 voices. The alternative was the more common 32-bit float, which is faster and saves a conversion.
