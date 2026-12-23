CC  ?= gcc
CXX ?= g++
CFLAGS   = -std=c11   -Wall -Wextra -Iinclude
CXXFLAGS = -std=c++17 -Wall -Wextra -Iinclude

demo: fibu_demo
	./fibu_demo

fibu_demo: src/galaxy.c src/dna.c src/binary.c src/vision.c src/universe.c examples/demo.c include/galaxy.h include/dna.h include/binary.h include/vision.h include/universe.h
	$(CC) $(CFLAGS) src/galaxy.c src/dna.c src/binary.c src/vision.c src/universe.c examples/demo.c -o fibu_demo

cpp: src/galaxy.c src/galaxy.cpp src/dna.c src/dna.cpp src/binary.c src/binary.cpp src/vision.c src/vision.cpp src/universe.c src/universe.cpp include/galaxy.h include/galaxy.hpp include/dna.h include/dna.hpp include/binary.h include/binary.hpp include/vision.h include/vision.hpp include/universe.h include/universe.hpp
	$(CC)  $(CFLAGS)   -c src/galaxy.c   -o galaxy_c.o
	$(CC)  $(CFLAGS)   -c src/dna.c      -o dna_c.o
	$(CXX) $(CXXFLAGS) -c src/galaxy.cpp -o galaxy_cpp.o
	$(CXX) $(CXXFLAGS) -c src/dna.cpp    -o dna_cpp.o
	$(CC)  $(CFLAGS)   -c src/binary.c   -o binary_c.o
	$(CXX) $(CXXFLAGS) -c src/binary.cpp -o binary_cpp.o
	$(CC)  $(CFLAGS)   -c src/vision.c   -o vision_c.o
	$(CXX) $(CXXFLAGS) -c src/vision.cpp -o vision_cpp.o
	$(CC)  $(CFLAGS)   -c src/universe.c   -o universe_c.o
	$(CXX) $(CXXFLAGS) -c src/universe.cpp -o universe_cpp.o
	@echo "C++ layer objects built OK"

.PHONY: packed-test
packed-test:
	$(CC) $(CFLAGS) -c src/packed_bits.c -o packed_bits.o
	$(CXX) $(CXXFLAGS) examples/packed_bits_test.cpp packed_bits.o -o packed_bits_test
	./packed_bits_test

clean:
	rm -f fibu_demo galaxy_c.o galaxy_cpp.o dna_c.o dna_cpp.o binary_c.o binary_cpp.o vision_c.o vision_cpp.o universe_c.o universe_cpp.o
	rm -f packed_bits.o packed_bits_test packed_bits_test.exe
