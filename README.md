

**[DevX Reference Resources](https://docs.devx.resmed.com/)**


# Deployment Process for ResAI Core Framework

The deployment process for the Roc 2 frontend has been automated using **GitHub Actions**. Authorized users and developers can now trigger the deployment pipeline directly from the GitHub interface.


---

## Steps to Trigger the GitHub Actions Workflow

### 1. Navigate to the Actions Tab  
Go to the **Actions** tab in your GitHub repository.

### 2. Select the Deployment Workflow  
In the list of available workflows on the left side of the page, click on:  
**"Deploy AI Docker-Compose to EC2"**.

### 3. Run the Workflow  
You will see all the previous runs of this workflow. To start a new deployment:  
- Click on **"Run workflow"** at the top right of the page.  
- Configure the workflow parameters as follows:


#### a. **Use workflow from**  
This refers to the branch where the workflow YAML file is located:
- `dev` → for branch `dev`
- `sit` → for branch `sit`
- `uat` → for branch `uat`
- `prod` → for branch `prod`

#### b. **Environment name to deploy to**  
Choose the target environment for the deployment. The environment variables will be set accordingly:
- **Development** → `rmd-app-mariana-dev`
- **Sit** → `rmd-app-mariana-dev`
- **Staging/UAT** → `rmd-app-mariana-dev`
- **Production** → `rmd-app-mariana-prod`


#### c. **Select Branch to deploy**  
Choose the appropriate branch for deployment.

Please wait for 20 mins for deployment to get done

This README ensures a structured and clear deployment process for all developers. 🚀
---

**Example for dev deployment**
- Use workflow from - dev
- Use Environment - rmd-app-mariana-dev
- Select Branch to deploy - dev

# Pull Request process
Any changes to the *main* branch of the repository need to follow the *pull request* process.
While creating a PR for the repository, template to be used to describe the changes in the PR is [here](https://github.com/resmed/devx-template-basic/blob/main/.github/pull_request_template.md)

# Contributing
If you have a suggestion that would make this better, please fork the repo and create a pull request. You can also simply open an issue with the tag "enhancement". 
Any contributions to this repository need to follow the following guidelines.

* Clone the repository locally
* Activate the git hooks (git config core.hooksPath .githooks)
* Create your Feature Branch (git checkout -b feature/AmazingFeature)
* Commit your Changes (git commit -m 'feat: Add some AmazingFeature')
* Push to the Branch (git push origin feature/AmazingFeature)
* Open a Pull Request
