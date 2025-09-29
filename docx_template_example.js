// Example of using the DOCX Template Polyfill
// This shows how the polyfill works in JavaScript

// Example 1: Basic usage with {{}} delimiters
function exampleBasicUsage() {
  // Your DOCX buffer (in real usage, this would be a proper DOCX file)
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  // Your payload object with key-value pairs
  const payload = {
    name: "John Doe",
    age: 30,
    city: "New York",
    isActive: true,
    salary: 50000.5,
  };

  // Uses {{}} delimiters
  // This will replace {{name}}, {{age}}, etc. in the DOCX
  const result = createReport(templateBuffer, payload);

  console.log("Created DOCX report with basic replacements");
  return result; // Base64 encoded DOCX
}

// Example 2: Business data
function exampleBusinessData() {
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  const payload = {
    customerName: "Alice Smith",
    orderTotal: 299.99,
    deliveryDate: "2024-03-15",
  };

  // Uses {{}} delimiters
  // This will replace {{customerName}}, {{orderTotal}}, etc.
  const result = createReport(templateBuffer, payload);

  console.log("Created DOCX report with business data");
  return result; // Base64 encoded DOCX
}

// Example 3: Report data
function exampleReportData() {
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  const payload = {
    title: "Annual Report",
    year: 2024,
    department: "Engineering",
  };

  // Uses {{}} delimiters
  // This will replace {{title}}, {{year}}, {{department}}
  const result = createReport(templateBuffer, payload);

  console.log("Created DOCX report with report data");
  return result; // Base64 encoded DOCX
}

// Example 4: Complex data types
function exampleComplexData() {
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  const payload = {
    employee: {
      name: "Bob Johnson",
      email: "bob@company.com",
    },
    skills: ["JavaScript", "Rust", "Python"],
    projects: [
      { name: "Project A", status: "Complete" },
      { name: "Project B", status: "In Progress" },
    ],
    active: true,
    rating: null,
  };

  // Arrays will be joined with commas
  // Objects will be converted to JSON
  // null values will be empty strings
  const result = createReport(templateBuffer, payload);

  console.log("Created DOCX report with complex data");
  return result; // Base64 encoded DOCX
}

// Example 5: Employee data
function exampleEmployeeData() {
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  const payload = {
    firstName: "Sarah",
    lastName: "Wilson",
    position: "Software Engineer",
    startDate: "2024-01-15",
  };

  // Uses {{}} delimiters
  // This will replace {{firstName}}, {{lastName}}, etc.
  const result = createReport(templateBuffer, payload);

  console.log("Created DOCX report with employee data");
  return result; // Base64 encoded DOCX
}

// Example 6: Financial data
function exampleFinancialData() {
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  const payload = {
    companyName: "Tech Corp",
    revenue: 1000000,
    growth: 15.5,
  };

  // Uses {{}} delimiters
  const result = createReport(templateBuffer, payload);

  console.log("Created DOCX report with financial data");
  return result; // Base64 encoded DOCX
}

// Advanced Example: Template with complex data
function exampleAdvancedTemplate() {
  const templateBuffer = new Uint8Array([
    /* your DOCX binary data */
  ]);

  const payload = {
    showDetails: true,
    items: [
      { name: "Item 1", price: 10.99 },
      { name: "Item 2", price: 25.5 },
      { name: "Item 3", price: 5.75 },
    ],
    total: 42.24,
    customerName: "Premium Customer",
  };

  // In your DOCX template, you can use:
  // - Basic replacements: {{customerName}}, {{total}}
  // - Complex data will be converted appropriately (arrays joined with commas, etc.)

  const result = createReport(templateBuffer, payload);

  console.log("Created advanced DOCX report with complex data");
  return result; // Base64 encoded DOCX
}

// Usage examples:
console.log("DOCX Template Polyfill Examples");
console.log("Uses {{variable}} syntax for all templates");
console.log("=========================================");

// Uncomment these to run the examples:
// exampleBasicUsage();
// exampleBusinessData();
// exampleReportData();
// exampleComplexData();
// exampleEmployeeData();
// exampleFinancialData();
// exampleAdvancedTemplate();
