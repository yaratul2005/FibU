CC  ?= gcc
CXX ?= g++
CFLAGS   = -std=c11   -Wall -Wextra -Iinclude
CXXFLAGS = -std=c++17 -Wall -Wextra -Iinclude

demo: fibu_demo
	./fibu_demo

fibu_demo: src/galaxy.c examples/demo.c include/galaxy.h
	$(CC) $(CFLAGS) src/galaxy.c examples/demo.c -o fibu_demo

cpp: src/galaxy.c src/galaxy.cpp include/galaxy.h include/galaxy.hpp
	$(CC)  $(CFLAGS)   -c src/galaxy.c   -o galaxy_c.o
	$(CXX) $(CXXFLAGS) -c src/galaxy.cpp -o galaxy_cpp.o
	@echo "C++ layer objects built OK"

clean:
	rm -f fibu_demo galaxy_c.o galaxy_cpp.o
