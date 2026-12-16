package
{
   import survarium.controls.FixedText;

   public dynamic class FixedTextTopNickname extends FixedText
   {

      public function FixedTextTopNickname()
      {
         super();
         textField.defaultTextFormat = textField.getTextFormat();
      }
   }
}
