package
{
   public dynamic class CheckBoxSharedCl extends CheckBoxShared
   {
      override protected function updateText() : void
      {
         super.updateText();
         if(textField) textField.width = 274;
      }
   }
}
