external function printf(str: string, ...): void;

public function main() {
	print_message();
	print_argument("argument passed to function");
}

public function print_message() {
	printf("Function call test");
}

public function print_argument(message: string) {
	printf("%s", message);
}
