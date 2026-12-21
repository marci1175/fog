external function printf(str: string, ...): void;

public function main(): int {
	print_message();
	print_argument("argument passed to function");
	return 0;
}

public function print_message(): void {
	printf("Function call test");
}

public function print_argument(message: string): void {
	printf("%s", message);
}
