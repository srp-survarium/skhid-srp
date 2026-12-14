package survarium.controls
{
   import scaleform.clik.controls.Label;
   import scaleform.clik.utils.ConstrainedElement;
   
   public class SrvLabel extends Label
   {
      
      public function SrvLabel()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         textField.defaultTextFormat = textField.getTextFormat();
      }
      
      protected function calculateHeight() : Number
      {
         var _loc2_:ConstrainedElement = null;
         if(constraints == null || textField == null)
         {
            return actualHeight;
         }
         if(!constraintsDisabled)
         {
            _loc2_ = constraints.getElement("textField");
         }
         return Math.ceil(textField.textHeight + _loc2_.top + _loc2_.bottom + 5);
      }
      
      override protected function alignForAutoSize() : void
      {
         super.alignForAutoSize();
         _height = this.calculateHeight();
      }
   }
}

